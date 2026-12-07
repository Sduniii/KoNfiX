// @ts-expect-error -- bun:test types are provided by the Bun test runner
import { describe, expect, it } from 'bun:test'
import type { FunctionBlockType } from '../types/knx'
import { createDefaultFunctionBlock } from './blockFactory'
import { lookupDpt } from './dptRegistry'

const ALL_BLOCK_TYPES: FunctionBlockType[] = [
  'LightController',
  'BlindController',
  'ClimateController',
  'SceneController',
  'StaircaseTimer',
  'LogicGate',
  'AstroSunProtection',
  'TimerScheduler',
  'ThresholdSwitch',
]

describe('blockFactory', () => {
  it('creates valid default function blocks for every FunctionBlockType with registered DPTs', () => {
    const ids = new Set<string>()

    for (const [index, blockType] of ALL_BLOCK_TYPES.entries()) {
      const block = createDefaultFunctionBlock(blockType, index, 'room-1')
      expect(block.id.length).toBeGreaterThan(0)
      expect(ids.has(block.id)).toBe(false)
      ids.add(block.id)

      expect(block.block_type).toBe(blockType)
      expect(block.room_id).toBe('room-1')
      expect(block.name).toContain(String(index + 1))
      expect(block.position).toEqual({ x: 380, y: 150 + index * 180 })
      expect(block.inputs.length).toBeGreaterThan(0)
      expect(block.outputs.length).toBeGreaterThan(0)

      for (const pin of block.inputs) {
        expect(pin.direction).toBe('Input')
        expect(pin.group_address_id).toBeNull()
        expect(lookupDpt(pin.dpt)).toBeDefined()
      }

      for (const pin of block.outputs) {
        expect(pin.direction).toBe('Output')
        expect(pin.group_address_id).toBeNull()
        expect(lookupDpt(pin.dpt)).toBeDefined()
      }
    }
  })

  it('respects custom positions and block-specific default parameters/pins', () => {
    const astro = createDefaultFunctionBlock('AstroSunProtection', 0, null, {
      x: 120,
      y: 240,
    })
    expect(astro.position).toEqual({ x: 120, y: 240 })
    expect(astro.room_id).toBeNull()
    const alarmPin = astro.outputs.find((p) => p.id === 'wind_alarm')
    expect(alarmPin?.dpt).toBe('1.005')
    expect(astro.parameters.facade_orientation_deg).toBe(180.0)

    const scene = createDefaultFunctionBlock('SceneController', 0, 'room-living')
    expect(scene.inputs.find((p) => p.id === 'scene')?.dpt).toBe('18.001')
    expect(scene.outputs.find((p) => p.id === 'scene_ctrl')?.dpt).toBe('18.001')
    expect(Array.isArray(scene.parameters.scenes)).toBe(true)
    expect(scene.parameters.scenes.length).toBe(5)

    const logic = createDefaultFunctionBlock('LogicGate', 2, 'room-hall')
    expect(logic.parameters.gate_type).toBe('AND')
  })
})
