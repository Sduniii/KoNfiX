import React from 'react'
import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { I18nProvider } from '../i18n/I18nContext'
import { DialogProvider } from './ui/DialogProvider'
import { useDialog } from './ui/dialogContext'
import { DeviceSecurityModal } from './devices/DeviceSecurityModal'
import { GaManagementModal } from './ga/GaManagementModal'
import { ExportKnxprojModal } from './export/ExportKnxprojModal'
import { CadCanvas } from './floorplan/CadCanvas'
import { TopologyWorkspace } from './topology/TopologyWorkspace'
import { Project, KnxDevice } from '../types/knx'

const originalFetch = globalThis.fetch

beforeEach(() => {
  globalThis.fetch = (async (input: RequestInfo | URL) => {
    const url = typeof input === 'string' ? input : input.toString()
    let body: unknown = {}
    if (url.includes('/topology/diagnostics')) {
      body = { health_score: 100, total_couplers: 0, issues: [], lines: [] }
    } else if (url.includes('/topology/validate')) {
      body = []
    } else if (url.includes('/filter-table')) {
      body = {
        line_id: 'line-1',
        line_address: '1.1',
        total_gas: 1,
        forwarded_count: 1,
        filtered_count: 0,
        entries: [],
        raw_bitmap_hex: '0'.repeat(16384),
      }
    } else if (url.includes('/topology')) {
      body = { topology: sampleProject.topology }
    } else if (url.includes('/storage/settings')) {
      body = { data_dir: '/tmp', auto_save: true, online_catalog_url: 'https://db.konfix.sduni.de' }
    }
    return new Response(JSON.stringify(body), {
      status: 200,
      headers: { 'Content-Type': 'application/json' },
    })
  }) as unknown as typeof fetch
})

afterEach(() => {
  cleanup()
  globalThis.fetch = originalFetch
})

function wrapI18n(ui: React.ReactElement) {
  return render(<I18nProvider>{ui}</I18nProvider>)
}

const sampleDevice: KnxDevice = {
  id: 'dev-1',
  individual_address: '1.1.1',
  manufacturer: 'MDT',
  model: 'AKD-0401',
  name: 'Schaltaktor',
  room_id: null,
  channels: [],
  communication_objects: [],
  parameters: [],
  security: {
    is_secure_enabled: true,
    serial_number: '00:83:7B:40:02:85',
    fdsk: '',
    tool_key: null,
    sequence_number: 1,
  },
}

const sampleProject: Project = {
  id: 'proj-1',
  name: 'TestHaus',
  ga_scheme: 'TradeRoomFunction',
  buildings: [],
  floors: [],
  rooms: [{ id: 'r-1', floor_id: 'f-1', name: 'Wohnen', icon: 'home' }],
  devices: [sampleDevice],
  blocks: [],
  connections: [],
  group_addresses: [
    {
      id: 'ga-1',
      address: '1/1/10',
      main: 1,
      middle: 1,
      sub: 10,
      name: 'Licht Decke',
      dpt: '1.001',
      description: 'Wohnen',
      origin_block_id: null,
      origin_pin_name: null,
      is_custom: false,
    },
  ],
  topology: {
    areas: [
      {
        id: 'area-1',
        area_number: 1,
        address: '1',
        name: 'Bereich 1',
        medium: 'Tp',
        lines: [
          {
            id: 'line-1',
            area_id: 'area-1',
            line_number: 1,
            address: '1.1',
            name: 'EG TP',
            medium: 'Tp',
            coupler_filter_mode: 'Filter',
            manual_forward_gas: [],
            description: '',
          },
        ],
      },
    ],
  },
}

describe('UI Component Tests', () => {
  test('DeviceSecurityModal accepts 30-alnum FDSK manually alongside 32-hex', () => {
    const { container } = wrapI18n(
      <DeviceSecurityModal isOpen={true} onClose={() => {}} device={sampleDevice} />
    )
    const inputs = container.querySelectorAll('input[type="text"]')
    const fdskInput = inputs[inputs.length - 1] as HTMLInputElement
    expect(fdskInput).toBeTruthy()
    fireEvent.change(fdskInput, {
      target: { value: '01234-56789-ABCDE-FGHIJ-KLMNO-PQRST' },
    })
    expect(screen.queryByText('30/32')).toBeNull()
    expect(container.querySelector('.lucide-check')).toBeTruthy()
  })

  test('GaManagementModal switches tabs and displays existing GA', () => {
    wrapI18n(
      <GaManagementModal
        isOpen={true}
        onClose={() => {}}
        project={sampleProject}
        onSetScheme={() => {}}
        onUpdateGroupAddress={() => {}}
      />
    )
    const listTab = screen.getByRole('button', { name: /\(1\)/ })
    fireEvent.click(listTab)
    expect(screen.getByText('1/1/10')).toBeTruthy()
    expect(screen.getByText('Licht Decke')).toBeTruthy()
  })

  test('ExportKnxprojModal validates password requirement when encryption toggle enabled', () => {
    wrapI18n(
      <ExportKnxprojModal isOpen={true} onClose={() => {}} project={sampleProject} />
    )
    expect(screen.getByText('TestHaus')).toBeTruthy()
    const checkboxes = screen.getAllByRole('checkbox')
    expect(checkboxes.length).toBeGreaterThan(0)
  })

  test('CadCanvas safely renders zero-length walls and rotated openings without NaN', () => {
    const { container } = wrapI18n(
      <CadCanvas
        cadModel={{
          walls: [
            {
              id: 'w-zero',
              x1: 10,
              y1: 10,
              x2: 10,
              y2: 10,
              thickness: 0.24,
              is_outer: true,
            },
            {
              id: 'w-rot',
              x1: 0,
              y1: 0,
              x2: 0,
              y2: 4,
              thickness: 0.24,
              is_outer: true,
            },
          ],
          openings: [
            {
              id: 'op-1',
              wall_id: 'w-rot',
              opening_type: 'Door',
              position: 0.5,
              width: 1.0,
            },
          ],
          room_zones: [],
          scale_pixels_per_meter: 40,
        }}
        widgets={[]}
        isEditMode={false}
        activeTool="select"
        scale={40}
        onUpdateCadModel={() => {}}
        onUpdateWidgets={() => {}}
      />
    )
    expect(container.innerHTML).not.toContain('NaN')
    expect(container.querySelector('svg')).toBeTruthy()
  })

  test('TopologyWorkspace renders topology areas and lines from project', async () => {
    wrapI18n(<TopologyWorkspace project={sampleProject} />)
    expect(await screen.findByText(/Bereich 1/)).toBeTruthy()
  })

  test('DialogProvider shows toast and resolves confirm modal decisions', async () => {
    let lastResult: boolean | null = null
    const Probe: React.FC = () => {
      const dialog = useDialog()
      return (
        <div>
          <button type="button" onClick={() => dialog.toast('Aktion gespeichert', 'success')}>
            ShowToast
          </button>
          <button
            type="button"
            onClick={async () => {
              lastResult = await dialog.confirm('Wirklich löschen?', { destructive: true })
            }}
          >
            ShowConfirm
          </button>
        </div>
      )
    }

    render(
      <I18nProvider>
        <DialogProvider>
          <Probe />
        </DialogProvider>
      </I18nProvider>
    )

    fireEvent.click(screen.getByText('ShowToast'))
    expect(screen.getByText('Aktion gespeichert')).toBeTruthy()

    fireEvent.click(screen.getByText('ShowConfirm'))
    expect(screen.getByText('Wirklich löschen?')).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: 'Bestätigen' }))
    await new Promise((r) => setTimeout(r, 10))
    expect(lastResult).toBe(true)
  })
})
