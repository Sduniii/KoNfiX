// @ts-expect-error -- bun:test types are provided by the Bun test runner
import { describe, expect, it } from 'bun:test'
import {
  STANDARD_DPTS,
  formatDptDisplay,
  lookupDpt,
  normalizeDpt,
} from './dptRegistry'

describe('dptRegistry', () => {
  it('includes 1.005, 1.019, and 7.600 with KNX-compliant metadata', () => {
    expect(STANDARD_DPTS['1.005']).toBeDefined()
    expect(STANDARD_DPTS['1.005'].name).toBe('DPT_Alarm')
    expect(STANDARD_DPTS['1.005'].format).toBe('B1')
    expect(STANDARD_DPTS['1.005'].isFloat).toBe(false)

    expect(STANDARD_DPTS['1.019']).toBeDefined()
    expect(STANDARD_DPTS['1.019'].name).toBe('DPT_Window_Door')
    expect(STANDARD_DPTS['1.019'].format).toBe('B1')
    expect(STANDARD_DPTS['1.019'].isFloat).toBe(false)

    expect(STANDARD_DPTS['7.600']).toBeDefined()
    expect(STANDARD_DPTS['7.600'].name).toBe('DPT_Absolute_Colour_Temperature')
    expect(STANDARD_DPTS['7.600'].unit).toBe('K')
    expect(STANDARD_DPTS['7.600'].format).toBe('U16')
    expect(STANDARD_DPTS['7.600'].isFloat).toBe(false)
    expect(STANDARD_DPTS['7.600'].min).toBe(0)
    expect(STANDARD_DPTS['7.600'].max).toBe(65535)
  })

  it('preserves 1..64 UI bounds and notes wire encoding for 17.001 and 18.001', () => {
    expect(STANDARD_DPTS['17.001'].min).toBe(1)
    expect(STANDARD_DPTS['17.001'].max).toBe(64)
    expect(STANDARD_DPTS['17.001'].format).toContain('0..63')

    expect(STANDARD_DPTS['18.001'].min).toBe(1)
    expect(STANDARD_DPTS['18.001'].max).toBe(64)
    expect(STANDARD_DPTS['18.001'].format).toContain('Bit 7')
  })

  it('normalizes ETS IDREFS whitespace-separated strings, DPST, DPT, and shorthand forms', () => {
    expect(normalizeDpt('')).toBe('1.001')
    expect(normalizeDpt('   ')).toBe('1.001')
    expect(normalizeDpt('DPST-1-1 DPST-1-2')).toBe('1.001')
    expect(normalizeDpt('DPST-1-5 DPST-1-6')).toBe('1.005')
    expect(normalizeDpt('  DPST-7-600   DPST-7-1  ')).toBe('7.600')
    expect(normalizeDpt('DPT-9 DPST-1-1')).toBe('9.001')
    expect(normalizeDpt('dpst-1-19')).toBe('1.019')
    expect(normalizeDpt('DPST-7-5')).toBe('7.005')
    expect(normalizeDpt('DPT-9')).toBe('9.001')
    expect(normalizeDpt('7.5')).toBe('7.005')
    expect(normalizeDpt('7')).toBe('7.001')
  })

  it('looks up exact DPTs and falls back to main group .001 when subtype is unknown', () => {
    expect(lookupDpt('DPST-1-5 DPST-1-6')?.name).toBe('DPT_Alarm')
    expect(lookupDpt('1.019')?.name).toBe('DPT_Window_Door')
    expect(lookupDpt('7.600')?.name).toBe('DPT_Absolute_Colour_Temperature')
    expect(lookupDpt('9.999')?.dpt).toBe('9.001')
    expect(lookupDpt('999.001')).toBeUndefined()
  })

  it('formats DPT values cleanly for DE (default) and EN locales', () => {
    expect(formatDptDisplay('1.001', true)).toBe('EIN (1)')
    expect(formatDptDisplay('1.001', '0')).toBe('AUS (0)')
    expect(formatDptDisplay('1.005', 1)).toBe('Alarm (1)')
    expect(formatDptDisplay('1.005', 0)).toBe('Kein Alarm (0)')
    expect(formatDptDisplay('1.005', 0, 'en')).toBe('No Alarm (0)')
    expect(formatDptDisplay('1.019', 1)).toBe('Offen (1)')
    expect(formatDptDisplay('1.019', 0)).toBe('Geschlossen (0)')
    expect(formatDptDisplay('1.019', 1, 'en')).toBe('Open (1)')
    expect(formatDptDisplay('5.001', 49.6)).toBe('50 %')
    expect(formatDptDisplay('9.001', 21.5)).toBe('21.5 °C')
    expect(formatDptDisplay('7.600', 3000)).toBe('3000 K')
  })

  it('normalizes DPT-X.YYY parity with backend dpt.rs and formats nullish unitless values as dash', () => {
    expect(normalizeDpt('DPT-9.004')).toBe('9.004')
    expect(lookupDpt('DPT-9.004')?.dpt).toBe('9.004')
    expect(formatDptDisplay('232.600', null)).toBe('–')
    expect(formatDptDisplay('17.001', undefined)).toBe('–')
  })
})
