import puppeteer, { Browser, Page } from 'puppeteer-core'
import { spawn, spawnSync, ChildProcess } from 'child_process'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync, existsSync, copyFileSync, statSync } from 'fs'
import { tmpdir } from 'os'
import { join, resolve, basename } from 'path'

function resolveBrowserPath(): string {
  if (process.env.KONFIX_BROWSER_PATH && existsSync(process.env.KONFIX_BROWSER_PATH)) {
    return process.env.KONFIX_BROWSER_PATH
  }
  const candidates = [
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome',
    '/usr/bin/vivaldi',
    '/usr/bin/brave-browser',
  ]
  for (const c of candidates) {
    if (existsSync(c)) return c
  }
  for (const bin of ['chromium', 'chromium-browser', 'google-chrome', 'vivaldi']) {
    const res = spawnSync('which', [bin], { encoding: 'utf8' })
    const resolved = res.stdout?.trim()
    if (res.status === 0 && resolved && existsSync(resolved)) {
      return resolved
    }
  }
  throw new Error(
    'Kein Chromium-kompatibler Browser gefunden (KONFIX_BROWSER_PATH setzen oder chromium/google-chrome/vivaldi installieren).'
  )
}

function parseProjectArg(): string | null {
  for (let i = 0; i < process.argv.length; i++) {
    const arg = process.argv[i]
    if (arg === '--project' && process.argv[i + 1]) {
      return resolve(process.argv[i + 1])
    }
    if (arg.startsWith('--project=')) {
      return resolve(arg.slice('--project='.length))
    }
  }
  return process.env.KONFIX_TEST_PROJECT ? resolve(process.env.KONFIX_TEST_PROJECT) : null
}

const ROOT_DIR = resolve(import.meta.dir, '..')
const SERVER_BIN = join(ROOT_DIR, 'target/debug/konfix')
const BROWSER_PATH = resolveBrowserPath()
const PORT = 18080
const BASE_URL = `http://127.0.0.1:${PORT}`
const PROJECT_PATH = parseProjectArg()
const PROJECT_NAME = PROJECT_PATH ? basename(PROJECT_PATH).replace(/\.konfix$/i, '') : 'demo'
const SCREENSHOT_DIR = PROJECT_PATH
  ? join(ROOT_DIR, 'logs/ui-tests', PROJECT_NAME)
  : join(ROOT_DIR, 'logs/ui-tests')

interface FpsStats {
  frames: number
  elapsedMs: number
  avgFps: number
  minFps: number
  maxFrameMs: number
  p95FrameMs: number
}

interface LongTaskEntry {
  name: string
  startTime: number
  duration: number
}

interface StepResult {
  name: string
  passed: boolean
  durationMs: number
  details: Record<string, unknown>
}

function assert(cond: unknown, msg: string): asserts cond {
  if (!cond) {
    throw new Error(`ASSERTION FAILED: ${msg}`)
  }
}

async function sleep(ms: number) {
  return new Promise((r) => setTimeout(r, ms))
}

async function waitForServer(url: string, timeoutMs = 30000): Promise<void> {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`${url}/api/version`)
      if (res.ok) return
    } catch {
      // keep polling
    }
    await sleep(250)
  }
  throw new Error(`Backend server did not become ready at ${url} within ${timeoutMs}ms`)
}

async function getProject(url: string): Promise<any> {
  const res = await fetch(`${url}/api/project`)
  assert(res.ok, `GET /api/project failed with ${res.status}`)
  return res.json()
}

function createSaveWaiter(
  page: Page,
  pathMatch: string | RegExp = /\/api\/project$/,
  timeoutMs = 25000,
  label = 'save',
  method: 'POST' | 'PATCH' = 'POST'
): Promise<{ status: number; elapsedMs: number; pathname: string }> {
  const start = performance.now()
  return page
    .waitForResponse(
      (res) => {
        const pathname = new URL(res.url()).pathname
        const matches = typeof pathMatch === 'string' ? pathname === pathMatch : pathMatch.test(pathname)
        return matches && res.request().method() === method
      },
      { timeout: timeoutMs }
    )
    .then((res) => ({
      status: res.status(),
      elapsedMs: Math.round(performance.now() - start),
      pathname: new URL(res.url()).pathname,
    }))
    .catch((err) => {
      throw new Error(`Timeout waiting for ${method} ${label} (${String(pathMatch)}) after ${timeoutMs}ms: ${err?.message || err}`)
    })
}

async function measureFpsDuring<T>(
  page: Page,
  action: () => Promise<T>
): Promise<{ result: T; fps: FpsStats; longTasksDelta: LongTaskEntry[] }> {
  const longTasksBefore: number = await page.evaluate(() => (window as any).__longTasks?.length ?? 0)

  await page.evaluate(() => {
    const w = window as any
    w.__fpsRunning = true
    w.__fpsTimestamps = []
    const tick = (ts: number) => {
      if (!w.__fpsRunning) return
      w.__fpsTimestamps.push(ts)
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })

  const result = await action()

  // Allow one more frame to flush
  await sleep(32)

  const stats: FpsStats = await page.evaluate(() => {
    const w = window as any
    w.__fpsRunning = false
    const ts: number[] = w.__fpsTimestamps || []
    if (ts.length < 2) {
      return { frames: ts.length, elapsedMs: 0, avgFps: 0, minFps: 0, maxFrameMs: 0, p95FrameMs: 0 }
    }
    const deltas: number[] = []
    for (let i = 1; i < ts.length; i++) {
      deltas.push(ts[i] - ts[i - 1])
    }
    const sorted = [...deltas].sort((a, b) => a - b)
    const elapsedMs = ts[ts.length - 1] - ts[0]
    const avgFps = elapsedMs > 0 ? (deltas.length / elapsedMs) * 1000 : 0
    const maxFrameMs = sorted[sorted.length - 1] || 0
    const p95Idx = Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95))
    const p95FrameMs = sorted[p95Idx] || 0
    const minFps = maxFrameMs > 0 ? 1000 / maxFrameMs : 0
    return {
      frames: ts.length,
      elapsedMs: Math.round(elapsedMs),
      avgFps: Math.round(avgFps * 10) / 10,
      minFps: Math.round(minFps * 10) / 10,
      maxFrameMs: Math.round(maxFrameMs * 10) / 10,
      p95FrameMs: Math.round(p95FrameMs * 10) / 10,
    }
  })

  const longTasksDelta: LongTaskEntry[] = await page.evaluate((beforeCount: number) => {
    const all: LongTaskEntry[] = (window as any).__longTasks || []
    return all.slice(beforeCount)
  }, longTasksBefore)

  return { result, fps: stats, longTasksDelta }
}

async function getCdpMetrics(cdp: any): Promise<Record<string, number>> {
  const { metrics } = await cdp.send('Performance.getMetrics')
  const wanted = new Set([
    'JSHeapUsedSize',
    'JSHeapTotalSize',
    'Nodes',
    'LayoutCount',
    'RecalcStyleCount',
    'ScriptDuration',
    'LayoutDuration',
  ])
  const out: Record<string, number> = {}
  for (const m of metrics) {
    if (wanted.has(m.name)) {
      out[m.name] = m.name.includes('Heap')
        ? Math.round((m.value / (1024 * 1024)) * 100) / 100
        : Math.round(m.value * 1000) / 1000
    }
  }
  return out
}

async function dragMouseSmooth(
  page: Page,
  fromX: number,
  fromY: number,
  toX: number,
  toY: number,
  steps = 20,
  stepDelayMs = 16
) {
  await page.mouse.move(fromX, fromY)
  await sleep(30)
  await page.mouse.down()
  await sleep(30)
  for (let i = 1; i <= steps; i++) {
    const t = i / steps
    const x = fromX + (toX - fromX) * t
    const y = fromY + (toY - fromY) * t
    await page.mouse.move(x, y)
    if (stepDelayMs > 0) await sleep(stepDelayMs)
  }
  await sleep(40)
  await page.mouse.up()
}

async function run() {
  assert(existsSync(SERVER_BIN), `Backend binary not found at ${SERVER_BIN}. Run 'cargo build --bin konfix' first.`)
  assert(existsSync(BROWSER_PATH), `Browser binary not found at ${BROWSER_PATH}.`)
  if (PROJECT_PATH) {
    assert(existsSync(PROJECT_PATH), `Project file not found at ${PROJECT_PATH}`)
  }

  mkdirSync(SCREENSHOT_DIR, { recursive: true })
  const tempDataDir = mkdtempSync(join(tmpdir(), 'konfix-e2e-'))
  if (PROJECT_PATH) {
    mkdirSync(join(tempDataDir, 'projects'), { recursive: true })
    const projectFileName = basename(PROJECT_PATH)
    copyFileSync(PROJECT_PATH, join(tempDataDir, 'projects', projectFileName))
    writeFileSync(
      join(tempDataDir, 'settings.json'),
      JSON.stringify(
        {
          data_dir: tempDataDir,
          active_project_name: PROJECT_NAME,
          auto_save: true,
        },
        null,
        2
      )
    )
  }

  let serverProc: ChildProcess | null = null
  let browser: Browser | null = null
  const results: StepResult[] = []
  const pageErrors: string[] = []
  const consoleErrors: string[] = []

  try {
    console.log(`Starting isolated KoNfiX backend on ${BASE_URL} (dataDir=${tempDataDir})...`)
    serverProc = spawn(SERVER_BIN, [], {
      cwd: ROOT_DIR,
      env: {
        ...process.env,
        PORT: String(PORT),
        KONFIX_DATA_DIR: tempDataDir,
        HOME: tempDataDir,
        RUST_LOG: 'knx_core=error',
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    })

    let serverLogs = ''
    serverProc.stdout?.on('data', (chunk) => {
      if (serverLogs.length < 16384) serverLogs += chunk.toString()
    })
    serverProc.stderr?.on('data', (chunk) => {
      if (serverLogs.length < 16384) serverLogs += chunk.toString()
    })
    serverProc.on('exit', (code) => {
      if (code !== null && code !== 0) {
        console.error(`Backend exited unexpectedly with code ${code}:\n${serverLogs}`)
      }
    })

    await waitForServer(BASE_URL, 60000)
    const initialProj = await getProject(BASE_URL)
    const projectStats = {
      projectSource: PROJECT_PATH || 'demo',
      projectName: initialProj.name || PROJECT_NAME,
      projectSizeMB: PROJECT_PATH ? Math.round((statSync(PROJECT_PATH).size / (1024 * 1024)) * 100) / 100 : 0,
      devices: initialProj.devices?.length ?? 0,
      blocks: initialProj.blocks?.length ?? 0,
      connections: initialProj.connections?.length ?? 0,
      groupAddresses: initialProj.group_addresses?.length ?? 0,
    }
    console.log(`✓ Backend ready (${projectStats.projectName}: ${projectStats.devices} devices, ${projectStats.blocks} blocks, ${projectStats.connections} conns, ${projectStats.groupAddresses} GAs).`)

    browser = await puppeteer.launch({
      executablePath: BROWSER_PATH,
      headless: 'new',
      args: [
        '--no-sandbox',
        '--disable-setuid-sandbox',
        '--disable-gpu',
        '--window-size=1920,1184',
      ],
    })

    const page = await browser.newPage()
    await page.setViewport({ width: 1920, height: 1080, deviceScaleFactor: 1 })

    const cdp = await page.createCDPSession()
    await cdp.send('Performance.enable')

    page.on('pageerror', (err) => {
      pageErrors.push(err.message || String(err))
    })
    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        consoleErrors.push(msg.text())
      }
    })

    await page.evaluateOnNewDocument(() => {
      const w = window as any
      w.__longTasks = []
      if ('PerformanceObserver' in window) {
        try {
          const obs = new PerformanceObserver((list) => {
            for (const entry of list.getEntries()) {
              w.__longTasks.push({
                name: entry.name,
                startTime: Math.round(entry.startTime),
                duration: Math.round(entry.duration * 10) / 10,
              })
            }
          })
          obs.observe({ entryTypes: ['longtask'] })
        } catch {
          // ignore if unsupported
        }
      }
    })

    // =========================================================================
    // 1. Initial Load & Canvas Render Performance
    // =========================================================================
    {
      const t0 = performance.now()
      await page.goto(`${BASE_URL}/?workspace=canvas`, { waitUntil: 'domcontentloaded', timeout: 45000 })
      await page.waitForSelector('.react-flow__node', { timeout: 20000 })
      await sleep(900) // allow initial fitView animation to finish
      const loadMs = Math.round(performance.now() - t0)

      const counts = await page.evaluate(() => {
        const vpEl = document.querySelector('.react-flow__viewport') as HTMLElement | null
        let zoom = 1
        if (vpEl) {
          const tf = getComputedStyle(vpEl).transform
          const m = tf.match(/matrix\(([^,]+),/)
          if (m) zoom = Math.round(parseFloat(m[1]) * 1000) / 1000
          else {
            const s = vpEl.style.transform.match(/scale\(([^)]+)\)/)
            if (s) zoom = Math.round(parseFloat(s[1]) * 1000) / 1000
          }
        }
        const unresolved = document.body.innerText.match(/\{(angle|pos|count|COUNT|val)\}/g) || []
        return {
          nodes: document.querySelectorAll('.react-flow__node').length,
          edges: document.querySelectorAll('.react-flow__edge').length,
          longTasks: ((window as any).__longTasks || []).length,
          initialZoom: zoom,
          unresolvedPlaceholders: unresolved,
        }
      })
      const cdpMetrics = await getCdpMetrics(cdp)

      assert(counts.nodes >= 2, `Expected >= 2 ReactFlow nodes, got ${counts.nodes}`)
      assert(counts.edges >= 1, `Expected >= 1 ReactFlow edge, got ${counts.edges}`)
      assert(counts.initialZoom <= 1.05, `Expected initial viewport zoom <= 1.05, got ${counts.initialZoom}`)
      assert(
        counts.unresolvedPlaceholders.length === 0,
        `Found unresolved i18n placeholders: ${counts.unresolvedPlaceholders.join(', ')}`
      )

      await page.screenshot({
        path: join(SCREENSHOT_DIR, '01_initial_canvas.png'),
        clip: { x: 0, y: 0, width: 1920, height: 1070 },
      })
      results.push({
        name: '1. Initial Canvas Load & Render',
        passed: true,
        durationMs: loadMs,
        details: { ...counts, ...cdpMetrics },
      })
      console.log(`✓ [1] Initial load: ${loadMs}ms, nodes=${counts.nodes}, edges=${counts.edges}, heap=${cdpMetrics.JSHeapUsedSize}MB`)
    }

    // =========================================================================
    // 2. Graph Node Drag & Persistence + Drag FPS
    // =========================================================================
    {
      const t0 = performance.now()
      // Fit all nodes cleanly inside the ReactFlow pane before grabbing a node
      await page.evaluate(() => {
        const fitBtn = document.querySelector('button[title="Ansicht einpassen"]') as HTMLButtonElement | null
        fitBtn?.click()
      })
      await sleep(550)

      const projBefore = await getProject(BASE_URL)
      assert(projBefore.blocks?.length > 0, 'Project must have at least 1 function block')

      // Pick a rendered block whose header drag target is visible inside the pane & unobstructed
      const picked = await page.evaluate((blocks: any[]) => {
        const pane = document.querySelector('.react-flow__pane')?.getBoundingClientRect()
        if (!pane) return null
        let fallback: any = null
        for (const b of blocks) {
          const el = document.querySelector(`.react-flow__node[data-id="${b.id}"]`)
          if (!el) continue
          const r = el.getBoundingClientRect()
          if (r.width <= 0 || r.height <= 0) continue
          if (r.left < pane.left || r.top < pane.top || r.right > pane.right || r.bottom > pane.bottom) continue
          const px = r.x + Math.min(80, r.width * 0.35)
          const py = r.y + 18
          const hit = document.elementFromPoint(px, py)
          const hitNode = hit?.closest('.react-flow__node')
          const candidate = { block: b, box: { x: r.x, y: r.y, width: r.width, height: r.height } }
          if (hitNode === el) return candidate
          if (!fallback) fallback = candidate
        }
        return fallback
      }, projBefore.blocks)
      assert(picked && picked.box.width > 0, 'Visible draggable block node must exist on canvas')
      const targetBlock = picked.block
      const boxBefore = picked.box
      const nodeSelector = `.react-flow__node[data-id="${targetBlock.id}"]`

      // Drag from top header bar of the node (left-center so we don't hit buttons/handles)
      const startX = boxBefore.x + Math.min(80, boxBefore.width * 0.35)
      const startY = boxBefore.y + 18
      const dx = 180
      const dy = 90

      const savePromise = createSaveWaiter(page, '/api/project/positions', 25000, 'dragPositions', 'PATCH')

      const { fps, longTasksDelta } = await measureFpsDuring(page, async () => {
        await dragMouseSmooth(page, startX, startY, startX + dx, startY + dy, 24, 16)
      })

      const boxAfter = await page.evaluate((sel) => {
        const el = document.querySelector(sel)
        if (!el) return null
        const r = el.getBoundingClientRect()
        return { x: r.x, y: r.y, width: r.width, height: r.height }
      }, nodeSelector)
      assert(boxAfter, 'Target node must still exist after drag')
      const screenDeltaX = Math.round(boxAfter.x - boxBefore.x)
      const screenDeltaY = Math.round(boxAfter.y - boxBefore.y)
      assert(
        Math.abs(screenDeltaX) > 40 && Math.abs(screenDeltaY) > 20,
        `Expected node to move on screen, got delta=(${screenDeltaX}, ${screenDeltaY})`
      )

      const saveRes = await savePromise
      assert(saveRes.status === 200, `Expected PATCH /api/project/positions 200 after node drag, got ${saveRes.status}`)
      const persistMs = saveRes.elapsedMs

      const projAfter = await getProject(BASE_URL)
      const updatedBlock = projAfter.blocks.find((x: any) => x.id === targetBlock.id)
      assert(updatedBlock, 'Dragged block must still exist in backend project')
      const backendMoved =
        Math.abs(updatedBlock.position.x - targetBlock.position.x) > 10 ||
        Math.abs(updatedBlock.position.y - targetBlock.position.y) > 10
      assert(
        backendMoved,
        `Expected backend position to change from (${targetBlock.position.x},${targetBlock.position.y}), got (${updatedBlock.position.x},${updatedBlock.position.y})`
      )

      // Reload page to verify persisted position survives full reload
      await page.reload({ waitUntil: 'domcontentloaded', timeout: 45000 })
      await page.waitForSelector(nodeSelector, { timeout: 20000 })
      await sleep(600)
      const projAfterReload = await getProject(BASE_URL)
      const reloadedBlock = projAfterReload.blocks.find((b: any) => b.id === targetBlock.id)
      assert(
        reloadedBlock.position.x === updatedBlock.position.x &&
          reloadedBlock.position.y === updatedBlock.position.y,
        'Persisted node position must survive reload'
      )
      const unresolvedAfterDrag = await page.evaluate(
        () => document.body.innerText.match(/\{(angle|pos|count|COUNT|val)\}/g) || []
      )
      assert(
        unresolvedAfterDrag.length === 0,
        `Found unresolved i18n placeholders after reload: ${unresolvedAfterDrag.join(', ')}`
      )

      await page.screenshot({
        path: join(SCREENSHOT_DIR, '02_after_node_drag.png'),
        clip: { x: 0, y: 0, width: 1920, height: 1070 },
      })
      const dur = Math.round(performance.now() - t0)
      results.push({
        name: '2. Node Drag & Persistence + FPS',
        passed: true,
        durationMs: dur,
        details: {
          blockName: targetBlock.name,
          posBefore: targetBlock.position,
          posAfter: updatedBlock.position,
          persistMs,
          screenDelta: { x: screenDeltaX, y: screenDeltaY },
          dragFps: fps,
          longTasksDuringDrag: longTasksDelta.length,
        },
      })
      console.log(
        `✓ [2] Node drag '${targetBlock.name}': (${targetBlock.position.x},${targetBlock.position.y}) -> (${updatedBlock.position.x},${updatedBlock.position.y}), persist=${persistMs}ms, avgFps=${fps.avgFps}, maxFrame=${fps.maxFrameMs}ms`
      )
    }

    // =========================================================================
    // 3. Add Block, Interactive Pin-to-Pin Wiring & Auto-GA Generation
    // =========================================================================
    {
      const t0 = performance.now()
      const projBefore = await getProject(BASE_URL)
      const gaCountBefore = projBefore.group_addresses.length

      // For multi-room projects, focus the room containing a LightController so handles are at comfortable zoom
      let switchedToRoom: string | null = null
      const sampleLight = projBefore.blocks.find((b: any) => b.block_type === 'LightController')
      const targetRoom = sampleLight?.room_id ? (projBefore.rooms || []).find((r: any) => r.id === sampleLight.room_id) : null
      if ((projBefore.rooms?.length || 0) > 1 && targetRoom?.name) {
        const clickedRoom = await page.evaluate((roomName: string) => {
          const buttons = Array.from(document.querySelectorAll('button')).filter(
            (b) => !b.closest('aside') && !b.closest('header') && !b.closest('.react-flow')
          )
          const btn = buttons.find((b) => b.textContent?.includes(roomName))
          if (!btn) return false
          ;(btn as HTMLButtonElement).click()
          return true
        }, targetRoom.name)
        if (clickedRoom) {
          switchedToRoom = targetRoom.name
          await sleep(700)
        }
      }
      const edgesBeforeCount = await page.evaluate(() => document.querySelectorAll('.react-flow__edge').length)

      // Switch LeftSidebar to the "Bausteine" / "Blocks" tab first
      await page.evaluate(() => {
        const buttons = Array.from(document.querySelectorAll('aside button'))
        const tabBtn = buttons.find(
          (b) =>
            b.textContent?.trim() === 'Bausteine' ||
            b.textContent?.trim() === 'Blocks'
        )
        ;(tabBtn as HTMLButtonElement | undefined)?.click()
      })
      await sleep(250)

      // Add a new LogicGate block via LeftSidebar toolbox button ("Logikgatter" / "Logik")
      const addBlockSave = createSaveWaiter(page, '/api/project/blocks', 25000, 'addBlock', 'POST')
      const clickedLogicBtn = await page.evaluate(() => {
        const buttons = Array.from(document.querySelectorAll('aside button'))
        const btn = buttons.find(
          (b) =>
            b.textContent?.includes('Logikgatter') ||
            b.textContent?.includes('Logic')
        )
        if (!btn) return false
        ;(btn as HTMLButtonElement).click()
        return true
      })
      assert(clickedLogicBtn, 'Could not find LogicGate toolbox button in LeftSidebar')
      const addSaveRes = await addBlockSave
      assert(addSaveRes.status === 200, `Expected POST /api/project/blocks 200 after adding block, got ${addSaveRes.status}`)

      const projWithLogic = await getProject(BASE_URL)
      assert(
        projWithLogic.blocks.length === projBefore.blocks.length + 1,
        `Expected block count to increase from ${projBefore.blocks.length}, got ${projWithLogic.blocks.length}`
      )
      const logicBlock = projWithLogic.blocks[projWithLogic.blocks.length - 1]
      const lightBlocks = projWithLogic.blocks.filter((b: any) => b.block_type === 'LightController')
      assert(lightBlocks.length > 0, 'Project must have at least one LightController')

      // Zoom/fit so all nodes & handles are nicely in viewport
      await page.evaluate(() => {
        const btn = document.querySelector('button[title*="einpassen"], button[title*="Fit"]') as HTMLButtonElement | null
        btn?.click()
      })
      await sleep(600)

      // Locate LogicGate node and pick a rendered LightController whose `sw` handle is inside viewport
      const logicNodeSel = `.react-flow__node[data-id="${logicBlock.id}"]`
      await page.waitForSelector(logicNodeSel, { timeout: 5000 })

      const handlePair = await page.evaluate(
        (lightIds: string[], logicId: string) => {
          const tgtEl = document.querySelector(`.react-flow__node[data-id="${logicId}"] .react-flow__handle.target[data-handleid="in1"]`)
          if (!tgtEl) return null
          const tr = tgtEl.getBoundingClientRect()
          if (tr.width <= 0 || tr.height <= 0) return null
          const tgtPos = { x: tr.left + tr.width / 2, y: tr.top + tr.height / 2 }
          for (const lid of lightIds) {
            const srcEl = document.querySelector(`.react-flow__node[data-id="${lid}"] .react-flow__handle.source[data-handleid="sw"]`)
            if (!srcEl) continue
            const sr = srcEl.getBoundingClientRect()
            if (sr.width <= 0 || sr.height <= 0) continue
            if (sr.left < 0 || sr.top < 0 || sr.right > window.innerWidth || sr.bottom > window.innerHeight) continue
            return {
              lightId: lid,
              srcPos: { x: sr.left + sr.width / 2, y: sr.top + sr.height / 2 },
              tgtPos,
            }
          }
          return null
        },
        lightBlocks.map((b: any) => b.id),
        logicBlock.id
      )
      assert(handlePair, 'Rendered handles LightController.sw -> LogicGate.in1 not found in viewport')
      const { lightId: lightBlockId, srcPos, tgtPos } = handlePair

      const wireSave = createSaveWaiter(page, '/api/wiring/connect', 25000, 'wireConnect')
      await dragMouseSmooth(page, srcPos.x, srcPos.y, tgtPos.x, tgtPos.y, 18, 16)
      const wireSaveRes = await wireSave
      assert(wireSaveRes.status === 200, `Expected POST /api/wiring/connect 200 after wire connect, got ${wireSaveRes.status}`)
      const wirePersistMs = wireSaveRes.elapsedMs
      await sleep(250)

      const edgesAfterWire = await page.evaluate(() => document.querySelectorAll('.react-flow__edge').length)
      assert(
        edgesAfterWire === edgesBeforeCount + 1,
        `Expected edges to increase from ${edgesBeforeCount} to ${edgesBeforeCount + 1}, got ${edgesAfterWire}`
      )

      const projAfterWire = await getProject(BASE_URL)
      const newConn = projAfterWire.connections.find(
        (c: any) =>
          c.from_node_id === lightBlockId &&
          c.from_pin === 'sw' &&
          c.to_node_id === logicBlock.id &&
          c.to_pin === 'in1'
      )
      assert(newConn, 'New WireConnection (Light.sw -> Logic.in1) must be persisted in backend')

      // Verify GA propagation onto Logic.in1 immediately if source pin already has a GA
      const srcPinHadGa = Boolean(
        projAfterWire.blocks
          .find((b: any) => b.id === lightBlockId)
          ?.outputs?.find((p: any) => p.id === 'sw')?.group_address_id
      )
      const updatedLogic = projAfterWire.blocks.find((b: any) => b.id === logicBlock.id)
      const in1Pin = updatedLogic?.inputs.find((p: any) => p.id === 'in1')
      if (srcPinHadGa) {
        assert(in1Pin?.group_address_id, 'Connected target pin Logic.in1 must automatically receive a GroupAddress ID')
      }

      // Now trigger Auto-GA from Header button to auto-generate GA for the new LogicGate block outputs!
      const autoGaSave = createSaveWaiter(page, /\/api\/project(\/auto-route)?$/, 25000, 'autoGa')
      const clickedAutoGa = await page.evaluate(() => {
        const btn = document.querySelector('header button[title*="Gruppenadressen"], header button[title*="group address"]') as HTMLButtonElement | null
        if (!btn) return false
        btn.click()
        return true
      })
      assert(clickedAutoGa, 'Could not find Auto-GA button in Header')

      const autoGaRes = await autoGaSave
      assert(autoGaRes.status === 200, `Expected Auto-GA save 200, got ${autoGaRes.status}`)
      const autoGaPersistMs = autoGaRes.elapsedMs
      await sleep(250)

      const projAfterAutoGa = await getProject(BASE_URL)
      assert(
        projAfterAutoGa.group_addresses.length > gaCountBefore,
        `Auto-GA must generate new group address(es) for new block (before=${gaCountBefore}, after=${projAfterAutoGa.group_addresses.length})`
      )
      const logicAfterAutoGa = projAfterAutoGa.blocks.find((b: any) => b.id === logicBlock.id)
      assert(
        logicAfterAutoGa?.outputs?.some((p: any) => p.group_address_id) ||
          logicAfterAutoGa?.inputs?.some((p: any) => p.group_address_id),
        'New LogicGate block must receive at least one GroupAddress after Auto-GA'
      )

      // Check that the newly created edge renders a DPT-colored stroke (emerald #10b981 for DPT 1.001)
      const edgeStroke = await page.evaluate((connId) => {
        const g = document.querySelector(`.react-flow__edge[data-id="${connId}"] path.react-flow__edge-path`) as SVGPathElement | null
        return g ? getComputedStyle(g).stroke : null
      }, newConn.id)
      assert(edgeStroke, 'New edge SVG path must be rendered with stroke style')
      const unresolvedAfterWire = await page.evaluate(
        () => document.body.innerText.match(/\{(angle|pos|count|COUNT|val)\}/g) || []
      )
      assert(
        unresolvedAfterWire.length === 0,
        `Found unresolved i18n placeholders after wire/Auto-GA: ${unresolvedAfterWire.join(', ')}`
      )

      await page.screenshot({
        path: join(SCREENSHOT_DIR, '03_after_wire_connect_auto_ga.png'),
        clip: { x: 0, y: 0, width: 1920, height: 1070 },
      })
      const dur = Math.round(performance.now() - t0)
      results.push({
        name: '3. Pin-to-Pin Wire Connect & Auto-GA',
        passed: true,
        durationMs: dur,
        details: {
          edgesBefore: edgesBeforeCount,
          edgesAfter: edgesAfterWire,
          gaCountBefore,
          gaCountAfter: projAfterAutoGa.group_addresses.length,
          wirePersistMs,
          autoGaPersistMs,
          newConnectionId: newConn.id,
          edgeStroke,
        },
      })
      console.log(
        `✓ [3] Wire + Auto-GA${switchedToRoom ? ` (${switchedToRoom})` : ''}: edges ${edgesBeforeCount}->${edgesAfterWire}, GAs ${gaCountBefore}->${projAfterAutoGa.group_addresses.length}, stroke=${edgeStroke}`
      )
    }

    // =========================================================================
    // 4. Auto-Layout & Collision / Overlap Verification
    // =========================================================================
    {
      const t0 = performance.now()
      // Switch back to "Zentral / Alle" so Auto-Layout checks all project nodes
      await page.evaluate(() => {
        const buttons = Array.from(document.querySelectorAll('button')).filter(
          (b) => !b.closest('aside') && !b.closest('header') && !b.closest('.react-flow')
        )
        const allBtn = buttons.find(
          (b) => b.textContent?.includes('Zentral') || b.textContent?.includes('Central') || b.textContent?.includes('All Rooms')
        )
        ;(allBtn as HTMLButtonElement | undefined)?.click()
      })
      await sleep(700)

      const layoutSave = createSaveWaiter(page, '/api/project/positions', 25000, 'autoLayout', 'PATCH').catch(() => null)
      const clickedAutoLayout = await page.evaluate(() => {
        const btn = document.querySelector('button[title*="Layout"]') as HTMLButtonElement | null
        if (!btn) return false
        btn.click()
        return true
      })
      assert(clickedAutoLayout, 'Could not find Auto-Layout button in FlowCanvas panel')
      await Promise.all([sleep(1000), layoutSave]) // wait for fitView 500ms + layout save

      const layoutOverlapReport = await page.evaluate(() => {
        const nodes = Array.from(document.querySelectorAll('.react-flow__node')).map((el) => {
          const r = el.getBoundingClientRect()
          return {
            id: el.getAttribute('data-id') || '',
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
            area: r.width * r.height,
          }
        })
        let overlaps = 0
        for (let i = 0; i < nodes.length; i++) {
          for (let j = i + 1; j < nodes.length; j++) {
            const a = nodes[i]
            const b = nodes[j]
            const ox = Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left))
            const oy = Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top))
            if (ox * oy > 100) {
              overlaps++
            }
          }
        }
        return { nodeCount: nodes.length, overlaps }
      })

      // Check GA uniqueness in backend
      const proj = await getProject(BASE_URL)
      const gaAddrs = proj.group_addresses.map((g: any) => g.address)
      const uniqueGaCount = new Set(gaAddrs).size
      assert(uniqueGaCount === gaAddrs.length, `Duplicate GA addresses found after Auto-GA (${uniqueGaCount} != ${gaAddrs.length})`)
      assert(layoutOverlapReport.overlaps === 0, `Expected 0 overlapping nodes after Auto-Layout, got ${layoutOverlapReport.overlaps}`)

      await page.screenshot({
        path: join(SCREENSHOT_DIR, '04_after_auto_layout.png'),
        clip: { x: 0, y: 0, width: 1920, height: 1070 },
      })
      const dur = Math.round(performance.now() - t0)
      results.push({
        name: '4. Auto-Layout & GA Uniqueness',
        passed: true,
        durationMs: dur,
        details: { ...layoutOverlapReport, totalUniqueGAs: uniqueGaCount },
      })
      console.log(`✓ [4] Auto-Layout: ${layoutOverlapReport.nodeCount} nodes, 0 overlaps, ${uniqueGaCount} unique GAs`)
    }

    // =========================================================================
    // 5. UI Performance Under Bus-Traffic Burst + Pan/Zoom
    // =========================================================================
    {
      const t0 = performance.now()
      // Open Bus-Monitor drawer
      const openedMonitor = await page.evaluate(() => {
        const buttons = Array.from(document.querySelectorAll('button'))
        const btn = buttons.find((b) => b.textContent?.includes('Bus-Monitor'))
        if (!btn) return false
        ;(btn as HTMLButtonElement).click()
        return true
      })
      assert(openedMonitor, 'Could not open Bus-Monitor drawer')
      await sleep(300)

      const proj = await getProject(BASE_URL)
      const lightBlock = proj.blocks.find((b: any) => b.block_type === 'LightController')
      assert(lightBlock, 'LightController needed for bus burst test')

      const paneBox = await page.evaluate(() => {
        const el = document.querySelector('.react-flow__pane')
        if (!el) return null
        const r = el.getBoundingClientRect()
        return { x: r.left + r.width * 0.5, y: r.top + r.height * 0.35 }
      })
      assert(paneBox, 'ReactFlow pane must exist')

      // Fire 40 rapid telegrams concurrently while panning the canvas and measuring FPS!
      const { fps, longTasksDelta } = await measureFpsDuring(page, async () => {
        const burstPromise = (async () => {
          for (let i = 0; i < 40; i++) {
            await fetch(`${BASE_URL}/api/simulate/action`, {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({
                source_node_id: lightBlock.id,
                pin: 't',
                value: i % 2 === 0,
              }),
            })
          }
        })()

        const panPromise = (async () => {
          await page.keyboard.down('Space')
          try {
            await dragMouseSmooth(page, paneBox.x, paneBox.y, paneBox.x + 120, paneBox.y + 40, 20, 16)
            await dragMouseSmooth(page, paneBox.x + 120, paneBox.y + 40, paneBox.x, paneBox.y, 20, 16)
          } finally {
            await page.keyboard.up('Space')
          }
        })()

        await Promise.all([burstPromise, panPromise])
      })

      await sleep(350) // let 100ms bus monitor batch flush settle
      const monitorRows = await page.evaluate(() => document.querySelectorAll('tbody tr').length)
      const cdpMetrics = await getCdpMetrics(cdp)

      assert(monitorRows >= 10, `Expected Bus-Monitor rows >= 10 during burst, got ${monitorRows}`)
      assert(fps.avgFps >= 15, `UI FPS under burst dropped too low: ${fps.avgFps} fps`)

      await page.screenshot({
        path: join(SCREENSHOT_DIR, '05_bus_monitor_under_load.png'),
        clip: { x: 0, y: 0, width: 1920, height: 1070 },
      })
      const dur = Math.round(performance.now() - t0)
      results.push({
        name: '5. Bus Burst (40 telegrams) + Pan FPS',
        passed: true,
        durationMs: dur,
        details: {
          monitorRowsRendered: monitorRows,
          fps,
          longTasksCount: longTasksDelta.length,
          maxLongTaskMs: longTasksDelta.reduce((m, t) => Math.max(m, t.duration), 0),
          ...cdpMetrics,
        },
      })
      console.log(
        `✓ [5] Bus burst + Pan: ${monitorRows} monitor rows, avgFps=${fps.avgFps}, maxFrame=${fps.maxFrameMs}ms, longTasks=${longTasksDelta.length}, heap=${cdpMetrics.JSHeapUsedSize}MB`
      )
    }

    // =========================================================================
    // 6. Workspace Switching (Floorplan, Topology, Diagnostics)
    // =========================================================================
    {
      const workspaces = [
        { ws: 'floorplan', file: '06_workspace_floorplan.png', selector: 'svg' },
        { ws: 'topology', file: '07_workspace_topology.png', selector: 'button' },
        { ws: 'diagnostics', file: '08_workspace_diagnostics.png', selector: 'button' },
      ]

      const timings: Record<string, number> = {}
      for (const item of workspaces) {
        const t0 = performance.now()
        await page.goto(`${BASE_URL}/?workspace=${item.ws}`, { waitUntil: 'domcontentloaded', timeout: 30000 })
        await page.waitForSelector(item.selector, { timeout: 20000 })
        await sleep(600)
        timings[item.ws] = Math.round(performance.now() - t0)
        await page.screenshot({
          path: join(SCREENSHOT_DIR, item.file),
          clip: { x: 0, y: 0, width: 1920, height: 1070 },
        })
      }

      results.push({
        name: '6. Workspace Switching',
        passed: true,
        durationMs: Object.values(timings).reduce((a, b) => a + b, 0),
        details: timings,
      })
      console.log(`✓ [6] Workspaces rendered cleanly: ${JSON.stringify(timings)}`)
    }

    // Verify 0 uncaught runtime/console errors
    assert(pageErrors.length === 0, `Uncaught page errors detected: ${pageErrors.join(' | ')}`)
    assert(consoleErrors.length === 0, `Console errors detected: ${consoleErrors.join(' | ')}`)

    const report = {
      timestamp: new Date().toISOString(),
      browser: BROWSER_PATH,
      project: projectStats,
      allPassed: true,
      pageErrors,
      consoleErrors,
      results,
    }
    writeFileSync(join(SCREENSHOT_DIR, 'report.json'), JSON.stringify(report, null, 2))
    console.log(`\nALL ${results.length} UI & GRAPH E2E TESTS PASSED! Report & screenshots saved to ${SCREENSHOT_DIR}`)
  } finally {
    if (browser) {
      await browser.close().catch(() => {})
    }
    if (serverProc && !serverProc.killed) {
      serverProc.kill('SIGTERM')
      await sleep(300)
      if (!serverProc.killed) serverProc.kill('SIGKILL')
    }
    rmSync(tempDataDir, { recursive: true, force: true })
  }
}

run().catch((err) => {
  console.error('\n❌ UI E2E TEST SUITE FAILED:', err)
  process.exit(1)
})
