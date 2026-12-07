import { useCallback, useEffect, useSyncExternalStore } from 'react'
import { KnxTelegram } from '../types/knx'

const MAX_TELEGRAMS = 250
const MAX_TELEGRAMS_PER_GA = 5
const BATCH_FLUSH_MS = 100
const EMPTY_TELEGRAMS: readonly KnxTelegram[] = Object.freeze([])

let telegramsState: KnxTelegram[] = []
const telegramsByGa = new Map<string, KnxTelegram[]>()
let isConnectedState = false
let isPausedState = false

let wsInstance: WebSocket | null = null
let reconnectTimeoutId: number | null = null
let flushTimeoutId: number | null = null
let pendingBatch: KnxTelegram[] = []
let activeConsumers = 0
let isDisposed = false

const connectionListeners = new Set<() => void>()
const telegramListListeners = new Set<() => void>()
const rawTelegramListeners = new Set<(telegram: KnxTelegram) => void>()
const gaListeners = new Map<string, Set<() => void>>()

function notifyConnection() {
  connectionListeners.forEach((cb) => cb())
}

function notifyTelegramList() {
  telegramListListeners.forEach((cb) => cb())
}

function flushPendingTelegrams() {
  flushTimeoutId = null
  if (pendingBatch.length === 0) return

  const batchToProcess = pendingBatch
  pendingBatch = []

  const touchedGas = new Set<string>()
  for (const tg of batchToProcess) {
    if (!tg.destination) continue
    const prev = telegramsByGa.get(tg.destination) ?? []
    telegramsByGa.set(tg.destination, [tg, ...prev].slice(0, MAX_TELEGRAMS_PER_GA))
    touchedGas.add(tg.destination)
  }

  const incomingNewestFirst = batchToProcess.reverse()
  const combined = [...incomingNewestFirst, ...telegramsState]
  telegramsState = combined.length > MAX_TELEGRAMS ? combined.slice(0, MAX_TELEGRAMS) : combined
  notifyTelegramList()

  touchedGas.forEach((ga) => {
    gaListeners.get(ga)?.forEach((cb) => cb())
  })
}

function scheduleFlush() {
  if (flushTimeoutId !== null) return
  flushTimeoutId = window.setTimeout(flushPendingTelegrams, BATCH_FLUSH_MS)
}

function cleanupSocket() {
  if (reconnectTimeoutId !== null) {
    clearTimeout(reconnectTimeoutId)
    reconnectTimeoutId = null
  }
  if (wsInstance) {
    wsInstance.onopen = null
    wsInstance.onmessage = null
    wsInstance.onclose = null
    wsInstance.onerror = null
    try {
      wsInstance.close()
    } catch {
      // ignore close errors
    }
    wsInstance = null
  }
  if (isConnectedState) {
    isConnectedState = false
    notifyConnection()
  }
}

function connectWebSocket() {
  if (isDisposed || activeConsumers <= 0) return
  cleanupSocket()

  const isTauriOrLocal =
    typeof window !== 'undefined' &&
    (window.location.protocol === 'file:' ||
      window.location.protocol === 'tauri:' ||
      window.location.hostname === 'tauri.localhost' ||
      (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined)
  const protocol = isTauriOrLocal
    ? 'ws:'
    : window.location.protocol === 'https:'
      ? 'wss:'
      : 'ws:'
  const host = isTauriOrLocal ? '127.0.0.1:8080' : window.location.host
  const wsUrl = `${protocol}//${host}/ws/bus`

  try {
    const ws = new WebSocket(wsUrl)
    wsInstance = ws

    ws.onopen = () => {
      if (isDisposed || wsInstance !== ws) return
      isConnectedState = true
      notifyConnection()
    }

    ws.onmessage = (event) => {
      try {
        const raw = JSON.parse(event.data)
        if (!raw) return

        // Always dispatch diagnostics events, even when bus monitor list is paused
        if (raw.event || !raw.destination) {
          if (raw.event) {
            window.dispatchEvent(new CustomEvent('knx-diagnostics-event', { detail: raw }))
          }
          return
        }

        if (isPausedState) return

        const telegram: KnxTelegram = raw
        rawTelegramListeners.forEach((cb) => {
          try {
            cb(telegram)
          } catch (err) {
            console.error('Telegram subscriber error:', err)
          }
        })

        pendingBatch.push(telegram)
        scheduleFlush()
      } catch (err) {
        console.error('Failed to parse telegram:', err)
      }
    }

    ws.onclose = () => {
      if (wsInstance !== ws) return
      wsInstance = null
      if (isConnectedState) {
        isConnectedState = false
        notifyConnection()
      }
      if (!isDisposed && activeConsumers > 0 && reconnectTimeoutId === null) {
        reconnectTimeoutId = window.setTimeout(() => {
          reconnectTimeoutId = null
          connectWebSocket()
        }, 2000)
      }
    }

    ws.onerror = (err) => {
      console.warn('WebSocket connection warning:', err)
      ws.close()
    }
  } catch (e) {
    console.error('WebSocket connection error:', e)
  }
}

function retainConnection() {
  activeConsumers += 1
  isDisposed = false
  if (activeConsumers === 1 && !wsInstance && reconnectTimeoutId === null) {
    connectWebSocket()
  }
  return () => {
    activeConsumers = Math.max(0, activeConsumers - 1)
    if (activeConsumers === 0) {
      isDisposed = true
      if (flushTimeoutId !== null) {
        clearTimeout(flushTimeoutId)
        flushTimeoutId = null
      }
      pendingBatch = []
      cleanupSocket()
    }
  }
}

export function clearBusTelegrams() {
  if (flushTimeoutId !== null) {
    clearTimeout(flushTimeoutId)
    flushTimeoutId = null
  }
  const prevGas = [...telegramsByGa.keys()]
  pendingBatch = []
  telegramsState = []
  telegramsByGa.clear()
  notifyTelegramList()
  prevGas.forEach((ga) => {
    gaListeners.get(ga)?.forEach((cb) => cb())
  })
}

export function toggleBusPause() {
  isPausedState = !isPausedState
  notifyConnection()
}

export function subscribeTelegram(listener: (telegram: KnxTelegram) => void): () => void {
  rawTelegramListeners.add(listener)
  return () => {
    rawTelegramListeners.delete(listener)
  }
}

function subscribeConnection(listener: () => void) {
  connectionListeners.add(listener)
  return () => {
    connectionListeners.delete(listener)
  }
}

function subscribeTelegramList(listener: () => void) {
  telegramListListeners.add(listener)
  return () => {
    telegramListListeners.delete(listener)
  }
}

export function useBusConnection() {
  useEffect(() => retainConnection(), [])
  const isConnected = useSyncExternalStore(subscribeConnection, () => isConnectedState)
  const isPaused = useSyncExternalStore(subscribeConnection, () => isPausedState)

  return {
    isConnected,
    isPaused,
    clearTelegrams: clearBusTelegrams,
    togglePause: toggleBusPause,
  }
}

export function useBusTelegrams() {
  useEffect(() => retainConnection(), [])
  return useSyncExternalStore(subscribeTelegramList, () => telegramsState)
}

export function useGaTelegrams(gaAddress?: string, enabled = true): readonly KnxTelegram[] {
  const subscribe = useCallback(
    (listener: () => void) => {
      if (!gaAddress || !enabled) return () => {}
      let set = gaListeners.get(gaAddress)
      if (!set) {
        set = new Set()
        gaListeners.set(gaAddress, set)
      }
      set.add(listener)
      return () => {
        set?.delete(listener)
        if (set && set.size === 0) {
          gaListeners.delete(gaAddress)
        }
      }
    },
    [gaAddress, enabled]
  )

  const getSnapshot = useCallback(
    () => (!gaAddress || !enabled ? EMPTY_TELEGRAMS : (telegramsByGa.get(gaAddress) ?? EMPTY_TELEGRAMS)),
    [gaAddress, enabled]
  )

  return useSyncExternalStore(subscribe, getSnapshot, () => EMPTY_TELEGRAMS)
}

export function useBusMonitor() {
  const { isConnected, isPaused, clearTelegrams, togglePause } = useBusConnection()
  const telegrams = useBusTelegrams()

  return {
    telegrams,
    isConnected,
    isPaused,
    clearTelegrams,
    togglePause,
  }
}
