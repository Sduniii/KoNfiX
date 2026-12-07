import { useSyncExternalStore } from 'react'
import { KnxTelegram } from '../types/knx'

type Listener = () => void

let blockStates = new Map<string, Record<string, any>>()
let gaTelegrams = new Map<string, KnxTelegram>()

const blockListeners = new Map<string, Set<Listener>>()
const gaListeners = new Map<string, Set<Listener>>()
const globalListeners = new Set<Listener>()

let pendingBlockPatches = new Map<string, Record<string, any>>()
let pendingGaTelegrams = new Map<string, KnxTelegram>()
let flushScheduled = false

function scheduleMicroFlush() {
  if (flushScheduled) return
  flushScheduled = true
  const run = () => {
    flushScheduled = false
    flushPendingLiveUpdates()
  }
  if (typeof requestAnimationFrame === 'function') {
    requestAnimationFrame(run)
  } else {
    setTimeout(run, 16)
  }
}

export function flushPendingLiveUpdates() {
  if (pendingBlockPatches.size === 0 && pendingGaTelegrams.size === 0) return

  const changedBlocks: string[] = []
  pendingBlockPatches.forEach((patch, blockId) => {
    const prev = blockStates.get(blockId) || {}
    let changed = false
    for (const key of Object.keys(patch)) {
      if (prev[key] !== patch[key]) {
        changed = true
        break
      }
    }
    if (changed) {
      blockStates.set(blockId, { ...prev, ...patch })
      changedBlocks.push(blockId)
    }
  })
  pendingBlockPatches = new Map()

  const changedGas: string[] = []
  pendingGaTelegrams.forEach((tg, addr) => {
    gaTelegrams.set(addr, tg)
    changedGas.push(addr)
  })
  pendingGaTelegrams = new Map()

  if (changedBlocks.length === 0 && changedGas.length === 0) return

  changedBlocks.forEach((blockId) => {
    blockListeners.get(blockId)?.forEach((fn) => fn())
  })
  changedGas.forEach((addr) => {
    gaListeners.get(addr)?.forEach((fn) => fn())
  })
  globalListeners.forEach((fn) => fn())
}

export function enqueueBlockStatePatch(blockId: string, patch: Record<string, any>) {
  const existing = pendingBlockPatches.get(blockId)
  pendingBlockPatches.set(blockId, existing ? { ...existing, ...patch } : patch)
  scheduleMicroFlush()
}

export function setLiveBlockStateImmediate(blockId: string, patch: Record<string, any>) {
  const prev = blockStates.get(blockId) || {}
  blockStates.set(blockId, { ...prev, ...patch })
  blockListeners.get(blockId)?.forEach((fn) => fn())
  globalListeners.forEach((fn) => fn())
}

export function enqueueGaTelegram(telegram: KnxTelegram) {
  if (!telegram.destination) return
  pendingGaTelegrams.set(telegram.destination, telegram)
  scheduleMicroFlush()
}

export function clearLiveBusStore() {
  blockStates = new Map()
  gaTelegrams = new Map()
  pendingBlockPatches = new Map()
  pendingGaTelegrams = new Map()
  flushScheduled = false
  blockListeners.forEach((set) => set.forEach((fn) => fn()))
  gaListeners.forEach((set) => set.forEach((fn) => fn()))
  globalListeners.forEach((fn) => fn())
}

export function getLiveBlockStateSnapshot(blockId: string): Record<string, any> | undefined {
  return blockStates.get(blockId)
}

export function getLiveGaTelegramSnapshot(gaAddress: string): KnxTelegram | undefined {
  return gaTelegrams.get(gaAddress)
}

export function subscribeBlockState(blockId: string, listener: Listener): () => void {
  let set = blockListeners.get(blockId)
  if (!set) {
    set = new Set()
    blockListeners.set(blockId, set)
  }
  set.add(listener)
  return () => {
    set?.delete(listener)
    if (set && set.size === 0) {
      blockListeners.delete(blockId)
    }
  }
}

export function subscribeGaTelegram(gaAddress: string, listener: Listener): () => void {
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
}

export function useLiveBlockState(
  blockId: string,
  baseState?: Record<string, any>
): Record<string, any> {
  const liveOverride = useSyncExternalStore(
    (cb) => subscribeBlockState(blockId, cb),
    () => getLiveBlockStateSnapshot(blockId),
    () => undefined
  )
  if (!liveOverride) return baseState || {}
  if (!baseState) return liveOverride
  return { ...baseState, ...liveOverride }
}

export function useLiveGaTelegram(gaAddress?: string): KnxTelegram | undefined {
  return useSyncExternalStore(
    (cb) => (gaAddress ? subscribeGaTelegram(gaAddress, cb) : () => {}),
    () => (gaAddress ? getLiveGaTelegramSnapshot(gaAddress) : undefined),
    () => undefined
  )
}
