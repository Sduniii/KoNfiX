import React from 'react'
import { afterEach, beforeEach, describe, expect, mock, test } from 'bun:test'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { I18nProvider } from './i18n/I18nContext'
import { DialogProvider } from './components/ui/DialogProvider'
import { Project } from './types/knx'

let latestCanvasProject: Project | null = null

mock.module('./services/useBusMonitor', () => ({
  clearBusTelegrams: () => {},
  toggleBusPause: () => {},
  subscribeTelegram: () => () => {},
  useBusConnection: () => ({
    isConnected: false,
    isPaused: false,
    clearTelegrams: () => {},
    togglePause: () => {},
  }),
  useBusTelegrams: () => [],
  useGaTelegrams: () => [],
  useBusMonitor: () => ({
    telegrams: [],
    isConnected: false,
    isPaused: false,
    clearTelegrams: () => {},
    togglePause: () => {},
  }),
}))

mock.module('./components/canvas/FlowCanvas', () => ({
  FlowCanvas: (props: {
    project: Project
    onDeleteBlocks?: (blockIds: string[]) => void
    onUpdateNodePosition?: (id: string, x: number, y: number) => void
  }) => {
    latestCanvasProject = props.project
    return (
      <div data-testid="mock-flow-canvas">
        <span data-testid="canvas-block-ids">
          {props.project.blocks.map((b) => b.id).join(',')}
        </span>
        <button
          type="button"
          data-testid="trigger-delete-block-a"
          onClick={() => props.onDeleteBlocks?.(['block-a'])}
        >
          Delete Block A
        </button>
        <button
          type="button"
          data-testid="trigger-move-block-b"
          onClick={() => props.onUpdateNodePosition?.('block-b', 333, 444)}
        >
          Move Block B
        </button>
      </div>
    )
  },
}))

const { App } = await import('./App')

interface RecordedRequest {
  method: string
  path: string
  body: unknown
}

const originalFetch = globalThis.fetch

function createSampleProject(): Project {
  return {
    id: 'proj-1',
    name: 'TestHaus',
    ga_scheme: 'TradeRoomFunction',
    buildings: [],
    floors: [{ id: 'floor-1', building_id: 'bldg-1', name: 'EG', level: 0 }],
    rooms: [{ id: 'room-1', floor_id: 'floor-1', name: 'Wohnen', icon: 'home' }],
    devices: [
      {
        id: 'device-1',
        individual_address: '1.1.1',
        manufacturer: 'MDT',
        model: 'AKD-0401',
        name: 'Schaltaktor',
        room_id: 'room-1',
        channels: [],
        communication_objects: [],
        parameters: [],
      },
    ],
    blocks: [
      {
        id: 'block-a',
        name: 'Klima Wohnen',
        block_type: 'ClimateController',
        room_id: 'room-1',
        position: { x: 100, y: 120 },
        inputs: [],
        outputs: [],
        parameters: {},
        state: {},
      },
      {
        id: 'block-b',
        name: 'Licht Flur',
        block_type: 'LightController',
        room_id: 'room-1',
        position: { x: 250, y: 200 },
        inputs: [],
        outputs: [],
        parameters: {},
        state: {},
      },
    ],
    connections: [
      {
        id: 'conn-a-out',
        from_node_id: 'block-a',
        from_pin: 'out',
        to_node_id: 'device-1',
        to_pin: 'ko-1',
      },
      {
        id: 'conn-other',
        from_node_id: 'block-b',
        from_pin: 'out',
        to_node_id: 'device-1',
        to_pin: 'ko-2',
      },
    ],
    group_addresses: [
      {
        id: 'ga-auto-a',
        address: '1/1/1',
        main: 1,
        middle: 1,
        sub: 1,
        name: 'Auto A',
        dpt: '1.001',
        description: '',
        origin_block_id: 'block-a',
        origin_pin_name: 'out',
        is_custom: false,
      },
      {
        id: 'ga-custom-ets',
        address: '4/0/15',
        main: 4,
        middle: 0,
        sub: 15,
        name: 'ETS Custom',
        dpt: '1.001',
        description: '',
        origin_block_id: null,
        origin_pin_name: null,
        is_custom: true,
      },
    ],
  }
}

function renderApp() {
  return render(
    <I18nProvider>
      <DialogProvider>
        <App />
      </DialogProvider>
    </I18nProvider>
  )
}

function parseJsonBody(init?: RequestInit): unknown {
  if (!init?.body || typeof init.body !== 'string') return undefined
  try {
    return JSON.parse(init.body)
  } catch {
    return init.body
  }
}

function normalizePath(input: RequestInfo | URL): string {
  const raw = typeof input === 'string' ? input : input.toString()
  try {
    return new URL(raw).pathname
  } catch {
    return raw.split('?')[0]
  }
}

describe('App delta block deletion and snapshot save', () => {
  let initialProject: Project
  let recordedMutations: RecordedRequest[]

  beforeEach(() => {
    latestCanvasProject = null
    initialProject = createSampleProject()
    recordedMutations = []
    localStorage.setItem('konfix_language', 'de')
  })

  afterEach(() => {
    cleanup()
    globalThis.fetch = originalFetch
  })

  function installFetchMock(
    customMutationHandler?: (
      method: string,
      path: string,
      body: unknown
    ) => Promise<Response> | Response | null
  ) {
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      const method = (init?.method || 'GET').toUpperCase()
      const path = normalizePath(input)
      const body = parseJsonBody(init)

      if (method !== 'GET') {
        recordedMutations.push({ method, path, body })
      }

      if (customMutationHandler) {
        const custom = await customMutationHandler(method, path, body)
        if (custom) return custom
      }

      if (method === 'GET' && path === '/api/project') {
        return new Response(JSON.stringify(initialProject), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        })
      }
      if (method === 'GET' && path === '/api/storage/view') {
        return new Response(JSON.stringify({}), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        })
      }
      if (method === 'GET' && path === '/api/version') {
        return new Response(JSON.stringify({ version: '2026.12.2' }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        })
      }
      if (method === 'GET' && path === '/api/gateway/status') {
        return new Response(
          JSON.stringify({
            connected: false,
            ip: null,
            port: 3671,
            protocol: 'ip_secure',
          }),
          { status: 200, headers: { 'Content-Type': 'application/json' } }
        )
      }
      if (method === 'GET' && path === '/api/bus/recorder/stats') {
        return new Response(
          JSON.stringify({
            is_recording: false,
            is_paused: false,
            total_telegrams: 0,
            bus_load_percent: 0,
            telegrams_per_minute: 0,
            buffer_capacity: 50000,
          }),
          { status: 200, headers: { 'Content-Type': 'application/json' } }
        )
      }

      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      })
    }) as unknown as typeof fetch
  }

  test('handleDeleteBlocks updates UI optimistically before server resolves and uses delta endpoint', async () => {
    let resolveDelete!: (res: Response) => void
    const deletePromise = new Promise<Response>((resolve) => {
      resolveDelete = resolve
    })

    installFetchMock((method, path) => {
      if (method === 'POST' && path === '/api/project/blocks/delete') {
        return deletePromise
      }
      return null
    })

    renderApp()

    const deleteBtn = await screen.findByTestId('trigger-delete-block-a')
    const initialDevicesRef = latestCanvasProject?.devices
    expect(initialDevicesRef).toBeDefined()
    expect(screen.getByTestId('canvas-block-ids').textContent).toBe('block-a,block-b')

    fireEvent.click(deleteBtn)

    // Optimistic update must take effect BEFORE the network request resolves
    await waitFor(() => {
      expect(screen.getByTestId('canvas-block-ids').textContent).toBe('block-b')
    })
    expect(latestCanvasProject?.connections.map((c) => c.id)).toEqual(['conn-other'])
    expect(latestCanvasProject?.group_addresses.map((g) => g.id)).toEqual(['ga-custom-ets'])
    expect(latestCanvasProject?.devices).toBe(initialDevicesRef)

    const deleteCalls = recordedMutations.filter((r) => r.path === '/api/project/blocks/delete')
    expect(deleteCalls).toHaveLength(1)
    expect(deleteCalls[0]).toEqual({
      method: 'POST',
      path: '/api/project/blocks/delete',
      body: { block_ids: ['block-a'] },
    })
    expect(recordedMutations.some((r) => r.path === '/api/project')).toBe(false)

    // Resolve server request and verify state stays clean
    resolveDelete(
      new Response(
        JSON.stringify({
          removed_block_ids: ['block-a'],
          removed_connection_ids: ['conn-a-out'],
          removed_ga_ids: ['ga-auto-a'],
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } }
      )
    )

    await waitFor(() => {
      expect(screen.getByTestId('canvas-block-ids').textContent).toBe('block-b')
    })
    expect(latestCanvasProject?.devices).toBe(initialDevicesRef)
  })

  test('handleDeleteBlocks rolls back block, connection, and auto-GA and shows German error toast on failure', async () => {
    installFetchMock((method, path) => {
      if (method === 'POST' && path === '/api/project/blocks/delete') {
        return new Response(JSON.stringify({ error: 'Disk full' }), {
          status: 500,
          statusText: 'Internal Server Error',
          headers: { 'Content-Type': 'application/json' },
        })
      }
      return null
    })

    renderApp()

    const deleteBtn = await screen.findByTestId('trigger-delete-block-a')
    expect(screen.getByTestId('canvas-block-ids').textContent).toBe('block-a,block-b')

    fireEvent.click(deleteBtn)

    await screen.findByText('Fehler beim Löschen der Bausteine: Disk full')

    await waitFor(() => {
      expect(latestCanvasProject?.blocks.map((b) => b.id).sort()).toEqual(['block-a', 'block-b'])
    })
    expect(latestCanvasProject?.connections.map((c) => c.id).sort()).toEqual([
      'conn-a-out',
      'conn-other',
    ])
    expect(latestCanvasProject?.group_addresses.map((g) => g.id).sort()).toEqual([
      'ga-auto-a',
      'ga-custom-ets',
    ])
  })

  test('handleSaveProject flushes positions, saves snapshot without project body, and saves view sequentially', async () => {
    installFetchMock((method, path) => {
      if (method === 'PATCH' && path === '/api/project/positions') {
        return new Response(JSON.stringify({ ok: true, updated: 1 }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        })
      }
      if (method === 'POST' && path === '/api/storage/projects/save') {
        return new Response(
          JSON.stringify({
            name: 'TestHaus',
            updated_at: '2026-12-07T15:56:00Z',
            device_count: 1,
            ga_count: 2,
            block_count: 2,
          }),
          { status: 200, headers: { 'Content-Type': 'application/json' } }
        )
      }
      return null
    })

    renderApp()

    const moveBtn = await screen.findByTestId('trigger-move-block-b')
    fireEvent.click(moveBtn)

    const saveBtn = await screen.findByTitle(/Projekt speichern \(Strg\+S\)/i)
    fireEvent.click(saveBtn)

    await waitFor(() => {
      expect(recordedMutations.some((r) => r.path === '/api/storage/view')).toBe(true)
    })

    expect(recordedMutations.map((r) => `${r.method} ${r.path}`)).toEqual([
      'PATCH /api/project/positions',
      'POST /api/storage/projects/save',
      'POST /api/storage/view',
    ])

    expect(recordedMutations[0].body).toEqual({
      positions: [{ id: 'block-b', x: 333, y: 444 }],
    })

    const saveBody = recordedMutations[1].body as Record<string, unknown>
    expect(saveBody).toEqual({ name: 'TestHaus' })
    expect('project' in saveBody).toBe(false)
    expect(recordedMutations.some((r) => r.path === '/api/project')).toBe(false)
  })

  test('handleSaveProject aborts without saving snapshot and shows German error toast if position patch fails', async () => {
    installFetchMock((method, path) => {
      if (method === 'PATCH' && path === '/api/project/positions') {
        return new Response('Position patch failed', {
          status: 500,
          statusText: 'Position patch failed',
        })
      }
      return null
    })

    renderApp()

    const moveBtn = await screen.findByTestId('trigger-move-block-b')
    fireEvent.click(moveBtn)

    const saveBtn = await screen.findByTitle(/Projekt speichern \(Strg\+S\)/i)
    fireEvent.click(saveBtn)

    await screen.findByText(/Fehler beim Speichern des Projekts:/)

    expect(recordedMutations.map((r) => `${r.method} ${r.path}`)).toEqual([
      'PATCH /api/project/positions',
    ])
    expect(recordedMutations.some((r) => r.path === '/api/storage/projects/save')).toBe(false)
    expect(recordedMutations.some((r) => r.path === '/api/storage/view')).toBe(false)
  })
})
