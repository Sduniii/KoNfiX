import { GlobalWindow } from 'happy-dom'

let initialized = false

export function ensureHappyDom(): void {
  if (initialized) return
  const win = new GlobalWindow({ url: 'http://localhost:5173/' })
  const globals: Record<string, unknown> = {
    window: win,
    document: win.document,
    navigator: win.navigator,
    HTMLElement: win.HTMLElement,
    SVGElement: win.SVGElement,
    Element: win.Element,
    Node: win.Node,
    Event: win.Event,
    CustomEvent: win.CustomEvent,
    MouseEvent: win.MouseEvent,
    KeyboardEvent: win.KeyboardEvent,
    getComputedStyle: win.getComputedStyle.bind(win),
    localStorage: win.localStorage,
    requestAnimationFrame: (cb: FrameRequestCallback) => setTimeout(() => cb(Date.now()), 0),
    cancelAnimationFrame: (id: number) => clearTimeout(id),
  }
  for (const [k, v] of Object.entries(globals)) {
    if (!(k in globalThis) || globalThis[k as keyof typeof globalThis] === undefined) {
      Object.defineProperty(globalThis, k, {
        value: v,
        configurable: true,
        writable: true,
      })
    }
  }
  initialized = true
}

ensureHappyDom()
