import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import { deleteProjectBlocks } from './api'
import { removeBlocksOptimistically } from '../utils/projectLiveSync'
import { Project } from '../types/knx'

const originalFetch = globalThis.fetch

afterEach(() => {
  globalThis.fetch = originalFetch
})

describe('deleteProjectBlocks', () => {
  let capturedUrl = ''
  let capturedInit: RequestInit | undefined

  beforeEach(() => {
    capturedUrl = ''
    capturedInit = undefined
  })

  test('sends POST /api/project/blocks/delete with block_ids and parses response', async () => {
    const responsePayload = {
      removed_block_ids: ['b-1', 'b-2'],
      removed_connection_ids: ['c-1'],
      removed_ga_ids: ['ga-1'],
    }

    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      capturedUrl = typeof input === 'string' ? input : input.toString()
      capturedInit = init
      return new Response(JSON.stringify(responsePayload), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      })
    }) as unknown as typeof fetch

    const result = await deleteProjectBlocks(['b-1', 'b-2'])

    expect(capturedUrl).toEndWith('/api/project/blocks/delete')
    expect(capturedInit?.method).toBe('POST')
    expect(capturedInit?.headers).toEqual({ 'Content-Type': 'application/json' })
    expect(JSON.parse(String(capturedInit?.body))).toEqual({ block_ids: ['b-1', 'b-2'] })
    expect(result).toEqual(responsePayload)
  })

  test('rejects with JSON error message on non-OK HTTP response', async () => {
    globalThis.fetch = (async () => {
      return new Response(JSON.stringify({ error: 'Block-Datenbank gesperrt' }), {
        status: 500,
        statusText: 'Internal Server Error',
        headers: { 'Content-Type': 'application/json' },
      })
    }) as unknown as typeof fetch

    await expect(deleteProjectBlocks(['b-1'])).rejects.toThrow('Block-Datenbank gesperrt')
  })

  test('rejects with statusText when non-OK body is not JSON', async () => {
    globalThis.fetch = (async () => {
      return new Response('Bad Gateway', {
        status: 502,
        statusText: 'Bad Gateway',
      })
    }) as unknown as typeof fetch

    await expect(deleteProjectBlocks(['b-1'])).rejects.toThrow('Bad Gateway')
  })

  test('rejects with German fallback message when error and statusText are empty', async () => {
    globalThis.fetch = (async () => {
      return new Response(JSON.stringify({}), {
        status: 500,
        statusText: '',
        headers: { 'Content-Type': 'application/json' },
      })
    }) as unknown as typeof fetch

    await expect(deleteProjectBlocks(['b-1'])).rejects.toThrow(
      'Bausteine konnten nicht gelöscht werden:'
    )
  })
})

describe('removeBlocksOptimistically', () => {
  function makeFixtureProject(): Project {
    return {
      id: 'proj-1',
      name: 'TestHaus',
      ga_scheme: 'TradeRoomFunction',
      buildings: [],
      floors: [],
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
          position: { x: 300, y: 200 },
          inputs: [],
          outputs: [],
          parameters: {},
          state: {},
        },
      ],
      connections: [
        {
          id: 'conn-out',
          from_node_id: 'block-a',
          from_pin: 'out',
          to_node_id: 'device-1',
          to_pin: 'ko-1',
        },
        {
          id: 'conn-in',
          from_node_id: 'block-b',
          from_pin: 'out',
          to_node_id: 'block-a',
          to_pin: 'in',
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
        {
          id: 'ga-custom-locked-a',
          address: '4/0/16',
          main: 4,
          middle: 0,
          sub: 16,
          name: 'Custom Locked On A',
          dpt: '1.001',
          description: '',
          origin_block_id: 'block-a',
          origin_pin_name: 'out',
          is_custom: true,
        },
        {
          id: 'ga-manual-unattached',
          address: '1/1/2',
          main: 1,
          middle: 1,
          sub: 2,
          name: 'Manual Unattached',
          dpt: '1.001',
          description: '',
          origin_block_id: null,
          origin_pin_name: null,
          is_custom: false,
        },
        {
          id: 'ga-auto-b',
          address: '1/1/3',
          main: 1,
          middle: 1,
          sub: 3,
          name: 'Auto B',
          dpt: '1.001',
          description: '',
          origin_block_id: 'block-b',
          origin_pin_name: 'out',
          is_custom: false,
        },
      ],
    }
  }

  test('removes targeted blocks, attached wires, and non-custom auto-GAs while preserving devices reference and custom GAs', () => {
    const project = makeFixtureProject()
    const prevDevices = project.devices

    const next = removeBlocksOptimistically(project, ['block-a'])

    expect(next.blocks.map((b) => b.id)).toEqual(['block-b'])
    expect(next.connections.map((c) => c.id)).toEqual(['conn-other'])
    expect(next.group_addresses.map((ga) => ga.id)).toEqual([
      'ga-custom-ets',
      'ga-custom-locked-a',
      'ga-manual-unattached',
      'ga-auto-b',
    ])
    expect(next.devices).toBe(prevDevices)
  })

  test('returns the exact project reference when blockIds is empty', () => {
    const project = makeFixtureProject()

    const next = removeBlocksOptimistically(project, [])

    expect(next).toBe(project)
  })
})
