let resolvedPort = 8080
let portInitPromise: Promise<number> | null = null

export function isTauriOrLocalRuntime(): boolean {
  if (typeof window === 'undefined') return false
  return (
    window.location.protocol === 'file:' ||
    window.location.protocol === 'tauri:' ||
    window.location.hostname === 'tauri.localhost' ||
    (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined
  )
}

export function isTauriIpcAvailable(): boolean {
  if (typeof window === 'undefined') return false
  return (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined
}

export async function initBackendPort(): Promise<number> {
  if (!isTauriIpcAvailable()) {
    return resolvedPort
  }
  if (!portInitPromise) {
    portInitPromise = (async () => {
      try {
        const { invoke } = await import('@tauri-apps/api/core')
        const port = await invoke<number>('get_backend_port')
        if (typeof port === 'number' && Number.isInteger(port) && port > 0 && port <= 65535) {
          resolvedPort = port
        }
      } catch (err) {
        console.warn('Could not query Tauri backend port, falling back to 8080:', err)
      }
      return resolvedPort
    })()
  }
  return portInitPromise
}

export function getBackendPort(): number {
  return resolvedPort
}

export function getApiBase(): string {
  return isTauriOrLocalRuntime() ? `http://127.0.0.1:${resolvedPort}/api` : '/api'
}

export async function getResolvedApiBase(): Promise<string> {
  await initBackendPort()
  return getApiBase()
}

export async function getResolvedWsUrl(): Promise<string> {
  await initBackendPort()
  if (typeof window === 'undefined') {
    return `ws://127.0.0.1:${resolvedPort}/ws/bus`
  }
  if (isTauriOrLocalRuntime()) {
    return `ws://127.0.0.1:${resolvedPort}/ws/bus`
  }
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
  return `${protocol}//${window.location.host}/ws/bus`
}

export function bytesToBase64Chunked(bytes: Uint8Array): string {
  const chunkSize = 0x8000
  const parts: string[] = []
  for (let i = 0; i < bytes.byteLength; i += chunkSize) {
    const slice = bytes.subarray(i, i + chunkSize)
    parts.push(String.fromCharCode(...slice))
  }
  return btoa(parts.join(''))
}

export async function fileToBase64(file: File): Promise<string> {
  if (typeof FileReader !== 'undefined') {
    return new Promise<string>((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => {
        const result = typeof reader.result === 'string' ? reader.result : ''
        const commaIdx = result.indexOf(',')
        resolve(commaIdx >= 0 ? result.slice(commaIdx + 1) : result)
      }
      reader.onerror = () => reject(reader.error || new Error('Datei konnte nicht gelesen werden'))
      reader.readAsDataURL(file)
    })
  }
  const buf = await file.arrayBuffer()
  return bytesToBase64Chunked(new Uint8Array(buf))
}

export async function downloadViaFetch(
  url: string,
  fallbackFilename: string,
  init?: RequestInit
): Promise<void> {
  const res = await fetch(url, init)
  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText)
    throw new Error(errText || `Download fehlgeschlagen (${res.status})`)
  }
  const blob = await res.blob()
  const contentDisposition = res.headers.get('Content-Disposition')
  let filename = fallbackFilename
  if (contentDisposition) {
    const match = contentDisposition.match(/filename="?([^"]+)"?/)
    if (match && match[1]) {
      filename = match[1]
    }
  }
  const blobUrl = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = blobUrl
  link.download = filename
  document.body.appendChild(link)
  link.click()
  document.body.removeChild(link)
  setTimeout(() => URL.revokeObjectURL(blobUrl), 1000)
}
