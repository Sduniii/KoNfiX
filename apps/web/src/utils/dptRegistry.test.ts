// @ts-expect-error -- bun:test types are provided by the Bun test runner
import { afterEach, describe, expect, it } from 'bun:test'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import React from 'react'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { I18nProvider } from '../i18n/I18nContext'
import { Position } from '@xyflow/react'
import { BusMonitor } from '../components/monitor/BusMonitor'
import { KnxWireEdge } from '../components/canvas/edges/KnxWireEdge'
import {
  STANDARD_DPTS,
  formatDptDisplay,
  lookupDpt,
  normalizeDpt,
} from './dptRegistry'

afterEach(() => {
  cleanup()
})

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

  it('looks up exact DPTs and falls back to main group .001 or first registered subtype', () => {
    expect(lookupDpt('DPST-1-5 DPST-1-6')?.name).toBe('DPT_Alarm')
    expect(lookupDpt('1.019')?.name).toBe('DPT_Window_Door')
    expect(lookupDpt('7.600')?.name).toBe('DPT_Absolute_Colour_Temperature')
    expect(lookupDpt('9.999')?.dpt).toBe('9.001')
    expect(lookupDpt('15.999')?.dpt).toBe('15.000')
    expect(lookupDpt('29.999')?.dpt).toBe('29.010')
    expect(lookupDpt('30.999')?.dpt).toBe('30.1010')
    expect(lookupDpt('31.999')?.dpt).toBe('31.101')
    expect(lookupDpt('206.999')?.dpt).toBe('206.100')
    expect(lookupDpt('232.999')?.dpt).toBe('232.600')
    expect(lookupDpt('242.999')?.dpt).toBe('242.600')
    expect(lookupDpt('251.999')?.dpt).toBe('251.600')
    expect(lookupDpt('999.001')).toBeUndefined()
  })

  it('fixes 6.001/6.010/6.020, 8.010, and 14.019/14.068 metadata parity', () => {
    expect(STANDARD_DPTS['6.001'].name).toBe('DPT_Percent_V8')
    expect(STANDARD_DPTS['6.001'].unit).toBe('%')
    expect(STANDARD_DPTS['6.001'].format).toBe('V8')
    expect(STANDARD_DPTS['6.001'].min).toBe(-128)
    expect(STANDARD_DPTS['6.001'].max).toBe(127)

    expect(STANDARD_DPTS['6.010'].name).toBe('DPT_Value_1_Count')
    expect(STANDARD_DPTS['6.010'].unit).toBe('Impulse')
    expect(STANDARD_DPTS['6.010'].format).toBe('V8')

    expect(STANDARD_DPTS['6.020'].name).toBe('DPT_Status_Mode3')
    expect(STANDARD_DPTS['6.020'].unit).toBe('')

    expect(STANDARD_DPTS['8.010'].name).toBe('DPT_Percent_V16')
    expect(STANDARD_DPTS['8.010'].unit).toBe('%')
    expect(STANDARD_DPTS['8.010'].isFloat).toBe(true)
    expect(STANDARD_DPTS['8.010'].step).toBe(0.01)

    expect(STANDARD_DPTS['14.019'].name).toBe('DPT_Value_Electric_Current')
    expect(STANDARD_DPTS['14.019'].unit).toBe('A')
    expect(STANDARD_DPTS['14.068'].name).toBe('DPT_Value_Common_Temperature')
    expect(STANDARD_DPTS['14.068'].unit).toBe('°C')
  })

  it('covers all standard KNX DPT families 1..31 and 200..284 with valid German metadata', () => {
    const allEntries = Object.values(STANDARD_DPTS)
    expect(allEntries.length).toBeGreaterThanOrEqual(460)

    for (const entry of allEntries) {
      expect(entry.dpt).toMatch(/^\d{1,3}\.\d{3,4}$/)
      expect(entry.name.length).toBeGreaterThan(0)
      expect(entry.descriptionDe.length).toBeGreaterThan(0)
      expect(entry.format.length).toBeGreaterThan(0)
      expect(entry.groupDe.length).toBeGreaterThan(0)
    }

    const expectedRepresentativeSubtypes: Array<[string, string, string]> = [
      ['1.1200', 'DPT_ConsumerProducer', ''],
      ['1.1201', 'DPT_EnergyDirection', ''],
      ['2.001', 'DPT_Switch_Control', ''],
      ['2.012', 'DPT_Invert_Control', ''],
      ['4.001', 'DPT_Char_ASCII', ''],
      ['4.002', 'DPT_Char_8859_1', ''],
      ['5.005', 'DPT_DecimalFactor', ''],
      ['5.006', 'DPT_Tariff', ''],
      ['5.100', 'DPT_FanStage', 'Stufe'],
      ['7.010', 'DPT_PropDataType', ''],
      ['8.011', 'DPT_Rotation_Angle', '°'],
      ['8.012', 'DPT_Length_m', 'm'],
      ['9.024', 'DPT_Power', 'kW'],
      ['9.030', 'DPT_Concentration_µgm3', 'µg/m³'],
      ['9.031', 'DPT_Coefficient', ''],
      ['10.001', 'DPT_TimeOfDay', ''],
      ['11.001', 'DPT_Date', ''],
      ['12.1200', 'DPT_VolumeLiquid_Litre', 'l'],
      ['12.1201', 'DPT_Volume_m3', 'm³'],
      ['13.002', 'DPT_FlowRate_m3/h', 'm³/h'],
      ['13.016', 'DPT_ActiveEnergy_MWh', 'MWh'],
      ['14.000', 'DPT_Value_Acceleration', 'm/s²'],
      ['14.057', 'DPT_Value_Power_Factor', 'cos Φ'],
      ['14.080', 'DPT_Value_ApparentPower', 'VA'],
      ['14.1200', 'DPT_Volume_Flux_Meter', 'm³/h'],
      ['14.1201', 'DPT_Volume_Flux_ls', 'l/s'],
      ['15.000', 'DPT_Access_Data', ''],
      ['16.000', 'DPT_String_ASCII', ''],
      ['16.001', 'DPT_String_8859_1', ''],
      ['19.001', 'DPT_DateTime', ''],
      ['20.102', 'DPT_HVACMode', ''],
      ['20.612', 'DPT_Converter_Control', ''],
      ['20.613', 'DPT_Converter_Data_Request', ''],
      ['20.1004', 'DPT_Medium', ''],
      ['20.1005', 'DPT_PB_Function', ''],
      ['20.1209', 'DPT_Type_TIC_Channel', ''],
      ['21.001', 'DPT_StatusGen', ''],
      ['21.1002', 'DPT_Security_Report', ''],
      ['21.1010', 'DPT_Channel_Activation_8', ''],
      ['21.1201', 'DPT_Phases_Status', ''],
      ['22.1000', 'DPT_Media', ''],
      ['22.1010', 'DPT_Channel_Activation_16', ''],
      ['23.001', 'DPT_OnOffAction', ''],
      ['23.102', 'DPT_HVAC_PB_Action', ''],
      ['24.001', 'DPT_VarString_8859_1', ''],
      ['25.1000', 'DPT_DoubleNibble', ''],
      ['26.001', 'DPT_SceneInfo', ''],
      ['27.001', 'DPT_CombinedInfoOnOff', ''],
      ['28.001', 'DPT_UTF-8', ''],
      ['29.010', 'DPT_ActiveEnergy_V64', 'Wh'],
      ['29.011', 'DPT_ApparantEnergy_V64', 'VAh'],
      ['29.012', 'DPT_ReactiveEnergy_V64', 'VARh'],
      ['30.1010', 'DPT_Channel_Activation_24', ''],
      ['31.101', 'DPT_PB_Action_HVAC_Extended', ''],
      ['200.100', 'DPT_Heat/Cool_Z', ''],
      ['203.101', 'DPT_WindSpeed_Z', 'm/s'],
      ['205.100', 'DPT_TempHVACAbs_Z', '°C'],
      ['207.600', 'DPT_StatusLightingActuator', '%'],
      ['217.001', 'DPT_Version', ''],
      ['221.001', 'DPT_SerNum', ''],
      ['228.1000', 'DPT_Adaptive_Selection', ''],
      ['229.001', 'DPT_MeteringValue', ''],
      ['230.1000', 'DPT_MBus_Address', ''],
      ['232.600', 'DPT_Colour_RGB', 'RGB'],
      ['235.001', 'DPT_Tariff_ActiveEnergy', 'Wh'],
      ['240.800', 'DPT_CombinedPosition', '%'],
      ['241.800', 'DPT_StatusSAB', '%'],
      ['242.600', 'DPT_Colour_xyY', ''],
      ['246.600', 'DPT_Battery_Info', '%'],
      ['249.600', 'DPT_Brightness_Colour_Temperature_Transition', ''],
      ['251.600', 'DPT_Colour_RGBW', '%'],
      ['255.001', 'DPT_GeographicalLocation', '°'],
      ['257.1200', 'DPT_Value_Electric_Current_3', 'A'],
      ['266.056', 'DPT_DateTime_Value_Power', 'W'],
      ['273.001', 'DPT_Forecast_Temperature', '°C'],
      ['275.100', 'DPT_TempRoomSetpSetF16[4]', '°C'],
      ['284.1200', 'DPT_DateTime_11_EnergyRegisters', 'Wh'],
    ]

    for (const [dpt, name, unit] of expectedRepresentativeSubtypes) {
      expect(STANDARD_DPTS[dpt]).toBeDefined()
      expect(STANDARD_DPTS[dpt].name).toBe(name)
      expect(STANDARD_DPTS[dpt].unit).toBe(unit)
    }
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
    expect(formatDptDisplay('1.100', 1)).toBe('Heizen (1)')
    expect(formatDptDisplay('1.1200', 0)).toBe('Verbraucher (0)')
    expect(formatDptDisplay('5.001', 49.6)).toBe('50 %')
    expect(formatDptDisplay('6.001', -25)).toBe('-25 %')
    expect(formatDptDisplay('6.010', 127)).toBe('127 Impulse')
    expect(formatDptDisplay('8.010', -12.34)).toBe('-12.34 %')
    expect(formatDptDisplay('9.001', 21.5)).toBe('21.5 °C')
    expect(formatDptDisplay('7.600', 3000)).toBe('3000 K')
    expect(formatDptDisplay('14.019', 1.25)).toBe('1.25 A')
    expect(formatDptDisplay('29.010', 123456)).toBe('123456 Wh')
    expect(formatDptDisplay('257.1200', '1.20 / 2.30 / 0.50 A')).toBe('1.20 / 2.30 / 0.50 A')
  })

  it('maintains 100% bidirectional ID, unit, and isFloat parity with crates/knx-core/src/dpt.rs', () => {
    const rustPath = resolve(import.meta.dir, '../../../../crates/knx-core/src/dpt.rs')
    const rustSrc = readFileSync(rustPath, 'utf-8')
    const tableMatch = rustSrc.match(/pub static STANDARD_DPTS:\s*&\[DptMeta\]\s*=\s*&\[([\s\S]*?)\n\];/)
    expect(tableMatch).not.toBeNull()

    const tableBody = tableMatch![1]
    const entryRegex =
      /dpt!\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*"([^"]*)"\s*,\s*"([^"]*)"\s*,\s*"([^"]*)"\s*,\s*(true|false)\s*,/g

    const backendDpts = new Map<string, { name: string; unit: string; isFloat: boolean }>()
    for (const match of tableBody.matchAll(entryRegex)) {
      const [, id, name, , unit, , isFloatStr] = match
      backendDpts.set(id, {
        name,
        unit,
        isFloat: isFloatStr === 'true',
      })
    }

    expect(backendDpts.size).toBeGreaterThanOrEqual(463)
    expect(Object.keys(STANDARD_DPTS).length).toBe(backendDpts.size)

    const missingInFrontend: string[] = []
    const unitMismatches: string[] = []
    const floatMismatches: string[] = []

    for (const [id, back] of backendDpts) {
      const front = STANDARD_DPTS[id]
      if (!front) {
        missingInFrontend.push(id)
        continue
      }
      if (front.unit !== back.unit) {
        unitMismatches.push(`${id}: front=${JSON.stringify(front.unit)} back=${JSON.stringify(back.unit)}`)
      }
      if (front.isFloat !== back.isFloat) {
        floatMismatches.push(`${id}: front=${front.isFloat} back=${back.isFloat}`)
      }
    }

    const missingInBackend = Object.keys(STANDARD_DPTS).filter((id) => !backendDpts.has(id))

    expect(missingInFrontend).toEqual([])
    expect(missingInBackend).toEqual([])
    expect(unitMismatches).toEqual([])
    expect(floatMismatches).toEqual([])
  })

  it('normalizes DPT-X.YYY parity with backend dpt.rs and formats nullish unitless values as dash', () => {
    expect(normalizeDpt('DPT-9.004')).toBe('9.004')
    expect(lookupDpt('DPT-9.004')?.dpt).toBe('9.004')
    expect(formatDptDisplay('232.600', null)).toBe('–')
    expect(formatDptDisplay('17.001', undefined)).toBe('–')
  })

  it('renders exact normalized DPT in BusMonitor even for unregistered subtypes, var, and Mgmt', () => {
    const telegrams = [
      {
        id: 'tg-1',
        timestamp: '16:12:27.000',
        source: '1.1.1',
        destination: '0/0/14',
        dpt: '14.999',
        telegram_type: 'Write',
        value_raw: [0x41, 0x20, 0x00, 0x00],
        value_formatted: '10.00',
      },
      {
        id: 'tg-2',
        timestamp: '16:12:28.000',
        source: '1.1.2',
        destination: '0/0/15',
        dpt: 'var',
        telegram_type: 'Write',
        value_raw: [0xde, 0xad],
        value_formatted: 'DE AD',
      },
      {
        id: 'tg-3',
        timestamp: '16:12:29.000',
        source: '1.1.252',
        destination: '1.1.5',
        dpt: 'Mgmt',
        telegram_type: 'Mgmt',
        value_raw: [],
        value_formatted: 'DeviceDescriptor_Read',
      },
    ]

    render(
      React.createElement(
        I18nProvider,
        null,
        React.createElement(BusMonitor, {
          telegrams,
          isConnected: true,
          isPaused: false,
          onClear: () => {},
          onTogglePause: () => {},
          project: null,
        })
      )
    )

    // Expand BusMonitor drawer
    fireEvent.click(screen.getByText(/Live KNX Bus-Monitor/i))

    const dpt14999 = screen.getByText('14.999')
    expect(dpt14999).toBeDefined()
    expect(dpt14999.getAttribute('title')).toContain('DPT_Value_Acceleration')

    expect(screen.getByText('var')).toBeDefined()
    expect(screen.getAllByText('Mgmt').length).toBeGreaterThanOrEqual(1)
  })

  it('preserves existing KnxWireEdge wire colors and maps newly added DPT families', () => {
    const cases: Array<[string, string]> = [
      ['1.001', '#10b981'],
      ['3.007', '#f59e0b'],
      ['5.001', '#f59e0b'],
      ['9.001', '#ec4899'],
      ['17.001', '#a855f7'],
      ['18.001', '#a855f7'],
      ['10.001', '#06b6d4'],
      ['11.001', '#06b6d4'],
      ['19.001', '#06b6d4'],
      ['16.000', '#14b8a6'],
      ['28.001', '#14b8a6'],
      ['232.600', '#d946ef'],
      ['242.600', '#d946ef'],
      ['251.600', '#d946ef'],
      ['20.102', '#6366f1'],
      ['21.001', '#6366f1'],
      ['22.1000', '#6366f1'],
    ]

    for (const [dpt, expectedColor] of cases) {
      const { container, unmount } = render(
        React.createElement(
          I18nProvider,
          null,
          React.createElement(
            'svg',
            null,
            React.createElement(KnxWireEdge, {
              id: `e-${dpt}`,
              source: 'a',
              target: 'b',
              sourceX: 0,
              sourceY: 0,
              targetX: 100,
              targetY: 100,
              sourcePosition: Position.Right,
              targetPosition: Position.Left,
              data: { dpt, showLiveTelegrams: false },
            })
          )
        )
      )
      const path = container.querySelector('.react-flow__edge-path') as SVGPathElement | null
      expect(path).not.toBeNull()
      expect(path?.style.stroke).toBe(expectedColor)
      unmount()
    }
  })
})
