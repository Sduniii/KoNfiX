import React, { useState, useMemo, useEffect, useCallback, useRef, memo } from 'react'
import { createPortal } from 'react-dom'
import { Handle, Position, useUpdateNodeInternals } from '@xyflow/react'
import {
  Cpu,
  Sliders,
  X,
  Search,
  Zap,
  Tag,
  Plus,
  ChevronDown,
  ChevronUp,
  Check,
  ArrowDownLeft,
  ArrowUpRight,
  Sparkles,
  ShieldCheck,
} from 'lucide-react'
import { KnxDevice, GroupAddress, CommunicationObject } from '../../../types/knx'
import { createProgrammingJob } from '../../../services/api'
import { useTranslation } from '../../../i18n/I18nContext'
import { useDialog } from '../../ui/dialogContext'


export interface KnxDeviceBlockNodeProps {
  id?: string
  data: {
    device: KnxDevice
    groupAddresses: GroupAddress[]
    isSimulating: boolean
    onAction?: (pin: string, value: any) => void
    onOpenSettings?: (device: KnxDevice) => void
    onRemove?: (deviceId: string) => void
    onUpdateVisibleKos?: (deviceId: string, koNumbers: number[]) => void
    pinSortY?: Record<string, number>
  }
}

export const KnxDeviceBlockNodeComponent: React.FC<KnxDeviceBlockNodeProps> = ({ id, data }) => {
  const { t, locale } = useTranslation()
  const dialog = useDialog()
  const { device, onAction, onOpenSettings, onRemove, onUpdateVisibleKos } = data
  const nodeId = id || device.id
  const updateNodeInternals = useUpdateNodeInternals()

  const kos: CommunicationObject[] = device.communication_objects || []

  // Determine isSensor vs Actuator
  const isSensor = useMemo(() => {
    const name = device.name.toLowerCase()
    const model = device.model.toLowerCase()
    return (
      name.includes('taster') ||
      model.includes('taster') ||
      name.includes('wetter') ||
      name.includes('sensor') ||
      name.includes('präsenz') ||
      name.includes('bewegung')
    )
  }, [device.name, device.model])

  // Initial visible KOs: use device.visible_ko_numbers if present,
  // otherwise fallback to KOs linked to GAs (Auto-Import rule), or empty (manual rule)
  const initialVisibleKos = useMemo(() => {
    if (device.visible_ko_numbers && device.visible_ko_numbers.length > 0) {
      return device.visible_ko_numbers
    }
    const linked = kos
      .filter(
        (k) =>
          (k.group_addresses && k.group_addresses.length > 0) ||
          (k.group_address_ids && k.group_address_ids.length > 0)
      )
      .map((k) => k.number)
    return linked
  }, [device.visible_ko_numbers, kos])

  const [visibleKos, setVisibleKos] = useState<number[]>(initialVisibleKos)
  const [isPickerOpen, setIsPickerOpen] = useState(false)
  const [pickerPos, setPickerPos] = useState<{ top: number; left: number } | null>(null)
  const popoverRef = useRef<HTMLDivElement | null>(null)
  const anchorButtonRef = useRef<HTMLButtonElement | null>(null)
  const [isCollapsed, setIsCollapsed] = useState(false)
  const [searchTerm, setSearchTerm] = useState('')
  const [pickerFilter, setPickerFilter] = useState<'all' | 'write' | 'transmit' | 'linked'>('all')
  const [selectedChannel, setSelectedChannel] = useState<string>('all')
  const [lastTriggeredKo, setLastTriggeredKo] = useState<number | null>(null)
  const testKoTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const [isFlashing, setIsFlashing] = useState(false)

  const computePickerPosition = useCallback((btn: HTMLButtonElement) => {
    const rect = btn.getBoundingClientRect()
    const popoverWidth = 380
    const popoverMaxHeight = 440
    const margin = 12
    const gap = 10

    let left = rect.right + gap
    if (left + popoverWidth > window.innerWidth - margin) {
      left = Math.max(margin, rect.left - popoverWidth - gap)
    }
    const top = Math.max(margin, Math.min(rect.top - 8, window.innerHeight - popoverMaxHeight - margin))
    return { top, left }
  }, [])

  const openPickerNextToButton = useCallback(
    (btn: HTMLButtonElement) => {
      anchorButtonRef.current = btn
      setPickerPos(computePickerPosition(btn))
      setIsPickerOpen(true)
    },
    [computePickerPosition]
  )

  useEffect(() => {
    if (!isPickerOpen) return

    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as globalThis.Node | null
      if (!target) return
      if (popoverRef.current?.contains(target)) return
      if (anchorButtonRef.current?.contains(target)) return
      setIsPickerOpen(false)
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setIsPickerOpen(false)
      }
    }
    const onResize = () => {
      if (anchorButtonRef.current) {
        setPickerPos(computePickerPosition(anchorButtonRef.current))
      }
    }

    document.addEventListener('pointerdown', onPointerDown)
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('resize', onResize)
    return () => {
      document.removeEventListener('pointerdown', onPointerDown)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('resize', onResize)
    }
  }, [isPickerOpen, computePickerPosition])

  const handleQuickFlash = async (e: React.MouseEvent) => {
    e.stopPropagation()
    setIsFlashing(true)
    try {
      const verifyBefore = localStorage.getItem('konfix_verify_before_flash') === 'true'
      await createProgrammingJob(device.id, verifyBefore ? 'Verify' : 'Partial')
    } catch (err: any) {
      dialog.toast(err.message || t('common.errStartFlashJob'), 'error')
    } finally {
      setIsFlashing(false)
    }
  }


  // Sync when device.visible_ko_numbers changes from server/parent
  useEffect(() => {
    if (device.visible_ko_numbers && device.visible_ko_numbers.length > 0) {
      setVisibleKos(device.visible_ko_numbers)
    }
  }, [device.visible_ko_numbers])

  useEffect(() => {
    return () => {
      if (testKoTimerRef.current) {
        clearTimeout(testKoTimerRef.current)
      }
    }
  }, [])

  // Extract distinct channel/group names from object_text (e.g. "Taste 1", "Taste 2", "Kanal A", "Global")
  const distinctChannels = useMemo(() => {
    const set = new Set<string>()
    kos.forEach((k) => {
      if (k.object_text && k.object_text.trim() !== '') {
        set.add(k.object_text.trim())
      }
    })
    return Array.from(set)
  }, [kos])

  // Helper to add a KO pin (guarantees 1:1 uniqueness)
  const handleAddKo = (koNumber: number) => {
    if (visibleKos.includes(koNumber)) return
    const updated = [...visibleKos, koNumber]
    setVisibleKos(updated)
    onUpdateVisibleKos?.(device.id, updated)
  }

  // Helper to remove a KO pin from node
  const handleRemoveKo = (koNumber: number, e?: React.MouseEvent) => {
    e?.stopPropagation()
    const updated = visibleKos.filter((n) => n !== koNumber)
    setVisibleKos(updated)
    onUpdateVisibleKos?.(device.id, updated)
  }

  // Add all linked KOs
  const handleAddAllLinked = () => {
    const linked = kos
      .filter(
        (k) =>
          (k.group_addresses && k.group_addresses.length > 0) ||
          (k.group_address_ids && k.group_address_ids.length > 0)
      )
      .map((k) => k.number)
    const set = new Set([...visibleKos, ...linked])
    const updated = Array.from(set)
    setVisibleKos(updated)
    onUpdateVisibleKos?.(device.id, updated)
  }

  // Add all KOs
  const handleAddAll = () => {
    const all = kos.map((k) => k.number)
    setVisibleKos(all)
    onUpdateVisibleKos?.(device.id, all)
  }

  // Clear all KOs (returns to minimalist state)
  const handleClearAll = () => {
    setVisibleKos([])
    onUpdateVisibleKos?.(device.id, [])
  }

  // Determine KO direction (Input vs Output)
  const getKoDirection = (ko: CommunicationObject): 'input' | 'output' => {
    const isTransmit = ko.flags.transmit
    const isWrite = ko.flags.write

    if (isTransmit && !isWrite) return 'output'
    if (isWrite && !isTransmit) return 'input'

    // If both flags are set, apply domain heuristic
    const nameLower = (
      (ko.function_text || '') +
      ' ' +
      (ko.object_text || '') +
      ' ' +
      (ko.name || '')
    ).toLowerCase()

    if (isSensor) {
      if (
        nameLower.includes('sperr') ||
        nameLower.includes('wert empfangen') ||
        nameLower.includes('led') ||
        nameLower.includes('eingang') ||
        nameLower.includes('uhrzeit') ||
        nameLower.includes('datum')
      ) {
        return 'input'
      }
      return 'output'
    } else {
      if (
        nameLower.includes('status') ||
        nameLower.includes('rückmeldung') ||
        nameLower.includes('istwert') ||
        nameLower.includes('info') ||
        nameLower.includes('ausgang')
      ) {
        return 'output'
      }
      return 'input'
    }
  }

  // Visible KO objects
  const visibleKoObjects = useMemo(() => {
    return visibleKos
      .map((num) => kos.find((k) => k.number === num))
      .filter((k): k is CommunicationObject => k !== undefined)
      .sort((a, b) => a.number - b.number)
  }, [visibleKos, kos])

  const sortByPinY = useCallback(
    (list: CommunicationObject[], prefix: 'in' | 'out') => {
      const hints = data.pinSortY
      if (!hints) return list
      return [...list].sort((a, b) => {
        const ay = hints[`${prefix}:ko-${a.number}`] ?? hints[`${prefix}:${a.number}`] ?? Number.POSITIVE_INFINITY
        const by = hints[`${prefix}:ko-${b.number}`] ?? hints[`${prefix}:${b.number}`] ?? Number.POSITIVE_INFINITY
        if (ay !== by) return ay - by
        return a.number - b.number
      })
    },
    [data.pinSortY]
  )

  // Split into Inputs and Outputs, sorted by connected target/source node Y (1A)
  const inputKos = useMemo(() => {
    const filtered = visibleKoObjects.filter((ko) => {
      const dir = getKoDirection(ko)
      return dir === 'input' || ko.flags.write
    })
    return sortByPinY(filtered, 'in')
  }, [visibleKoObjects, isSensor, sortByPinY])

  const outputKos = useMemo(() => {
    const filtered = visibleKoObjects.filter((ko) => {
      const dir = getKoDirection(ko)
      return dir === 'output' || ko.flags.transmit
    })
    return sortByPinY(filtered, 'out')
  }, [visibleKoObjects, isSensor, sortByPinY])

  const pinOrderKey = useMemo(
    () => `${inputKos.map((k) => k.number).join(',')}|${outputKos.map((k) => k.number).join(',')}`,
    [inputKos, outputKos]
  )

  // Update React Flow handle coordinates whenever pins, collapse state or pin sort order changes
  useEffect(() => {
    if (nodeId) {
      updateNodeInternals(nodeId)
    }
  }, [nodeId, pinOrderKey, isCollapsed, updateNodeInternals])

  // Filtered KOs in the Add Pin Popover
  const pickerKos = useMemo(() => {
    return kos.filter((ko) => {
      // 1. Channel filter
      if (selectedChannel !== 'all' && ko.object_text?.trim() !== selectedChannel) {
        return false
      }

      // 2. Tab filter
      if (pickerFilter === 'write' && !ko.flags.write) return false
      if (pickerFilter === 'transmit' && !ko.flags.transmit) return false
      if (
        pickerFilter === 'linked' &&
        (!ko.group_addresses || ko.group_addresses.length === 0) &&
        (!ko.group_address_ids || ko.group_address_ids.length === 0)
      ) {
        return false
      }

      // 3. Search term
      if (searchTerm.trim() !== '') {
        const q = searchTerm.toLowerCase().trim()
        const matchNum = ko.number.toString() === q || `#${ko.number}` === q
        const matchObj = ko.object_text?.toLowerCase().includes(q)
        const matchFunc = ko.function_text?.toLowerCase().includes(q)
        const matchDpt = ko.dpt?.toLowerCase().includes(q)
        const matchGa = ko.group_addresses?.some((g) => g.toLowerCase().includes(q))
        return matchNum || matchObj || matchFunc || matchDpt || matchGa
      }

      return true
    })
  }, [kos, selectedChannel, pickerFilter, searchTerm])

  const handleTestKo = (ko: CommunicationObject, e: React.MouseEvent) => {
    e.stopPropagation()
    setLastTriggeredKo(ko.number)
    if (testKoTimerRef.current) {
      clearTimeout(testKoTimerRef.current)
    }
    testKoTimerRef.current = setTimeout(() => {
      testKoTimerRef.current = null
      setLastTriggeredKo(null)
    }, 800)
    onAction?.(`ko-${ko.number}`, true)
  }

  const unaddedCount = kos.length - visibleKos.length

  const isUnassigned = !device.individual_address || device.individual_address === '-.-.-' || device.individual_address.trim() === ''

  return (
    <div
      className={`rounded-2xl border-2 bg-slate-900 shadow-xl transition-[border-color,box-shadow,background-color] duration-150 select-none relative ${
        isUnassigned
          ? 'border-red-500 shadow-red-950/40 ring-2 ring-red-500/50'
          : isSensor
          ? 'border-amber-500/70 shadow-amber-950/30 ring-1 ring-amber-500/20'
          : 'border-sky-500/70 shadow-sky-950/30 ring-1 ring-sky-500/20'
      } ${isCollapsed ? 'w-72' : 'w-[330px]'}`}
      style={{ minWidth: isCollapsed ? 280 : 320 }}
    >
      {/* Blueprint Header */}
      <div
        className={`flex items-center justify-between border-b border-slate-800 px-3 py-2 rounded-t-2xl bg-gradient-to-r ${
          isUnassigned
            ? 'from-slate-950 via-red-950/30 to-slate-950'
            : isSensor
            ? 'from-slate-950 via-amber-950/25 to-slate-950'
            : 'from-slate-950 via-sky-950/25 to-slate-950'
        }`}
      >
        <div className="flex items-center gap-2 min-w-0 flex-1">
          <div
            className={`p-1.5 rounded-lg border shrink-0 shadow-inner ${
              isUnassigned
                ? 'bg-red-500/20 text-red-400 border-red-500/40 shadow-red-500/20'
                : isSensor
                ? 'bg-amber-500/20 text-amber-400 border-amber-500/40 shadow-amber-500/20'
                : 'bg-sky-500/20 text-sky-400 border-sky-500/40 shadow-sky-500/20'
            }`}
          >
            <Cpu className="w-4 h-4" />
          </div>

          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <span
                className={`font-mono text-[11px] font-bold px-1.5 py-0.5 rounded-md border shrink-0 shadow-sm ${
                  isUnassigned
                    ? 'bg-red-950 text-red-300 border-red-700 font-bold animate-pulse'
                    : isSensor
                    ? 'bg-amber-950 text-amber-300 border-amber-700/60'
                    : 'bg-sky-950 text-sky-300 border-sky-700/60'
                }`}
                title={isUnassigned ? t('nodes.deviceBlock.missingAddressTooltip') : undefined}
              >
                {isUnassigned ? t('nodes.deviceBlock.missingAddress') : device.individual_address}
              </span>
              {device.security?.is_secure_enabled && (
                <span title={t('nodes.deviceBlock.secureActiveTooltip')}>
                  <ShieldCheck className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                </span>
              )}
              <span className="text-xs font-bold text-slate-100 truncate" title={device.name}>
                {device.name}
              </span>
            </div>
            <div className="text-[10px] text-slate-400 truncate mt-0.5 font-medium">
              {device.manufacturer} · {device.model}
            </div>
          </div>
        </div>

        {/* Header Action Buttons */}
        <div className="flex items-center gap-1.5 shrink-0 ml-2">
          {/* Quick Flash */}
          <button
            type="button"
            onClick={handleQuickFlash}
            disabled={isFlashing}
            title={t('nodes.deviceBlock.quickFlashTooltip')}
            className={`p-1.5 rounded-lg transition-all disabled:opacity-50 ${
              isFlashing
                ? 'text-amber-400 bg-amber-500/20 border border-amber-500/50 shadow-[0_0_10px_rgba(251,191,36,0.3)] animate-pulse'
                : 'text-slate-400 hover:text-amber-400 hover:bg-amber-500/10'
            }`}
          >
            <Zap className={`w-3.5 h-3.5 ${isFlashing ? 'animate-bounce text-amber-400' : ''}`} />
          </button>

          {/* + Pin Button */}
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation()
              if (isPickerOpen) {
                setIsPickerOpen(false)
              } else {
                openPickerNextToButton(e.currentTarget)
              }
            }}
            className={`px-2.5 py-1 rounded-lg text-[10px] font-semibold border flex items-center gap-1 transition-all ${
              isPickerOpen
                ? 'bg-sky-400 text-slate-950 border-sky-300 shadow-md shadow-sky-500/40'
                : 'bg-slate-800/90 text-sky-300 border-slate-700 hover:bg-sky-500/20 hover:border-sky-500/50'
            }`}
            title={t('nodes.deviceBlock.addPinTooltip')}
          >
            <Plus className="w-3 h-3" />
            <span>{t('nodes.deviceBlock.pinLabel')}</span>
            {unaddedCount > 0 && (
              <span className="text-[9px] font-mono bg-slate-900/90 px-1 py-0.2 rounded text-slate-400">
                +{unaddedCount}
              </span>
            )}
          </button>

          {/* Settings / Inspector */}
          {onOpenSettings && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation()
                onOpenSettings(device)
              }}
              title={t('nodes.deviceBlock.openKoModalTooltip')}
              className="p-1.5 rounded-lg text-slate-400 hover:text-sky-300 hover:bg-sky-500/10 transition-colors"
            >
              <Sliders className="w-3.5 h-3.5" />
            </button>
          )}

          {/* Collapse */}
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation()
              setIsCollapsed(!isCollapsed)
            }}
            title={isCollapsed ? t('common.details') : t('common.close')}
            className="p-1.5 rounded-lg text-slate-400 hover:text-slate-200 hover:bg-slate-800 transition-colors"
          >
            {isCollapsed ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronUp className="w-3.5 h-3.5" />}
          </button>

          {/* Remove from canvas */}
          {onRemove && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation()
                onRemove(device.id)
              }}
              title={t('inspector.removeFromCanvas')}
              className="p-1.5 rounded-lg text-slate-400 hover:text-red-400 hover:bg-red-500/10 transition-colors"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Main Pin Area (when not collapsed) */}
      {!isCollapsed && (
        <div className="p-2 space-y-2 bg-slate-950/80 rounded-b-2xl">
          {/* Minimalist Default State: No Pins Added */}
          {visibleKoObjects.length === 0 ? (
            <div className="py-5 px-3 text-center rounded-xl border border-dashed border-slate-800 bg-slate-900/40 space-y-1.5">
              <div className="text-slate-300 text-xs font-semibold flex items-center justify-center gap-1.5">
                <Sparkles className="w-4 h-4 text-sky-400" />
                <span>{t('nodes.deviceBlock.compactMode')}</span>
              </div>
              <div className="text-[11px] text-slate-400 max-w-[260px] mx-auto leading-relaxed">
                {t('nodes.deviceBlock.compactModeDesc')}
              </div>
              <div className="pt-1">
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation()
                    openPickerNextToButton(e.currentTarget)
                  }}
                  className="px-3 py-1 bg-sky-500/15 hover:bg-sky-500/25 text-sky-300 border border-sky-500/40 rounded-lg text-xs font-semibold transition-all inline-flex items-center gap-1.5 shadow-sm shadow-sky-950"
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>{t('nodes.deviceBlock.addPin')}</span>
                </button>
              </div>
            </div>
          ) : (
            <div className="space-y-2">
              {/* SECTION 1: EINGÄNGE (Inputs / Left Handles) */}
              {inputKos.length > 0 && (
                <div className="space-y-1">
                  <div className="flex items-center justify-between px-1 text-[10px] font-bold uppercase tracking-wider text-sky-400 border-b border-sky-900/40 pb-0.5">
                    <span className="flex items-center gap-1">
                      <ArrowDownLeft className="w-3 h-3" />
                      <span>{t('nodes.deviceBlock.inputsTitle')}</span>
                    </span>
                    <span className="font-mono text-[9px] bg-sky-950 px-1.5 py-0.2 rounded border border-sky-800/60">
                      {inputKos.length}
                    </span>
                  </div>

                  <div className="space-y-1">
                    {inputKos.map((ko) => {
                      const isTriggered = lastTriggeredKo === ko.number
                      const isLinked = (ko.group_addresses && ko.group_addresses.length > 0) || (ko.group_address_ids && ko.group_address_ids.length > 0)
                      const koFnText = (locale === 'en' && ko.function_text_en) ? ko.function_text_en : (ko.function_text || ko.name)
                      const koObjText = (locale === 'en' && ko.object_text_en) ? ko.object_text_en : ko.object_text

                      return (
                        <div
                          key={`in-${ko.number}`}
                          title={`#${ko.number} ${koFnText}${koObjText ? ` (${koObjText})` : ''}${ko.dpt ? ` · DPT ${ko.dpt}` : ''}${ko.group_addresses?.length ? ` → [${ko.group_addresses.join(', ')}]` : ''}`}
                          className={`relative flex items-center justify-between px-2 py-1 rounded-md border transition-colors group ${
                            isTriggered
                              ? 'bg-sky-500/20 border-sky-400'
                              : isLinked
                              ? 'bg-slate-900/90 border-slate-800 hover:border-sky-700/60'
                              : 'bg-slate-900/50 border-slate-800/50 hover:border-slate-700'
                          }`}
                        >
                          {/* PROMINENT BLUEPRINT PIN HANDLE (LEFT EDGE) MIT ERWEITERTER FANGZONE */}
                          <Handle
                            type="target"
                            position={Position.Left}
                            id={`ko-${ko.number}`}
                            style={{ left: -7, top: '50%', transform: 'translateY(-50%)' }}
                            className="!w-3.5 !h-3.5 !bg-sky-400 !border-2 !border-slate-950 shadow-[0_0_8px_rgba(56,189,248,0.9)] hover:!scale-125 !cursor-crosshair transition-transform z-20 after:content-[''] after:absolute after:-inset-2.5 after:pointer-events-auto"
                            title={`Eingang #${ko.number} (${ko.dpt ? `DPT ${ko.dpt}` : 'DPT ?'}): ${koFnText}${ko.group_addresses?.length ? ` → [${ko.group_addresses.join(', ')}]` : ''}`}
                          />

                          {/* Kompakte einzeilige Input-Zeile */}
                          <div className="flex items-center gap-1.5 min-w-0 flex-1 pl-1">
                            <span className="font-mono text-[9px] font-bold text-sky-400 bg-sky-950/80 px-1 py-0.2 rounded border border-sky-800/60 shrink-0">
                              #{ko.number}
                            </span>
                            <span className="text-[11px] font-medium text-slate-100 truncate">
                              {koFnText}
                            </span>
                            {ko.group_addresses?.slice(0, 1).map((ga) => (
                              <span
                                key={ga}
                                className="text-[9px] font-mono font-bold px-1 py-0.2 rounded bg-sky-950 text-sky-300 border border-sky-700/80 inline-flex items-center gap-0.5 shrink-0"
                              >
                                <Tag className="w-2 h-2 text-sky-400" />
                                {ga}
                              </span>
                            ))}
                            {ko.group_addresses && ko.group_addresses.length > 1 && (
                              <span className="text-[9px] font-mono text-sky-400 shrink-0">
                                +{ko.group_addresses.length - 1}
                              </span>
                            )}
                          </div>

                          {/* Pin Remove (Hide) Button */}
                          <button
                            type="button"
                            onClick={(e) => handleRemoveKo(ko.number, e)}
                            title={t('nodes.deviceBlock.hidePin')}
                            className="p-0.5 rounded text-slate-500 hover:text-red-400 hover:bg-red-500/10 opacity-30 group-hover:opacity-100 transition-opacity shrink-0 ml-1"
                          >
                            <X className="w-3 h-3" />
                          </button>
                        </div>
                      )
                    })}
                  </div>
                </div>
              )}

              {/* SECTION 2: AUSGÄNGE (Outputs / Right Handles) */}
              {outputKos.length > 0 && (
                <div className="space-y-1">
                  <div className="flex items-center justify-between px-1 text-[10px] font-bold uppercase tracking-wider text-amber-400 border-b border-amber-900/40 pb-0.5">
                    <span className="flex items-center gap-1">
                      <ArrowUpRight className="w-3 h-3" />
                      <span>{t('nodes.deviceBlock.outputsTitle')}</span>
                    </span>
                    <span className="font-mono text-[9px] bg-amber-950 px-1.5 py-0.2 rounded border border-amber-800/60">
                      {outputKos.length}
                    </span>
                  </div>

                  <div className="space-y-1">
                    {outputKos.map((ko) => {
                      const isTriggered = lastTriggeredKo === ko.number
                      const isLinked = (ko.group_addresses && ko.group_addresses.length > 0) || (ko.group_address_ids && ko.group_address_ids.length > 0)
                      const koFnText = (locale === 'en' && ko.function_text_en) ? ko.function_text_en : (ko.function_text || ko.name)
                      const koObjText = (locale === 'en' && ko.object_text_en) ? ko.object_text_en : ko.object_text

                      return (
                        <div
                          key={`out-${ko.number}`}
                          title={`#${ko.number} ${koFnText}${koObjText ? ` (${koObjText})` : ''}${ko.dpt ? ` · DPT ${ko.dpt}` : ''}${ko.group_addresses?.length ? ` → [${ko.group_addresses.join(', ')}]` : ''}`}
                          className={`relative flex items-center justify-between px-2 py-1 rounded-md border transition-colors group ${
                            isTriggered
                              ? 'bg-amber-500/20 border-amber-400'
                              : isLinked
                              ? 'bg-slate-900/90 border-slate-800 hover:border-amber-700/60'
                              : 'bg-slate-900/50 border-slate-800/50 hover:border-slate-700'
                          }`}
                        >
                          {/* Pin Remove & Test actions on the left side of output row */}
                          <div className="flex items-center gap-1 shrink-0 mr-1">
                            <button
                              type="button"
                              onClick={(e) => handleRemoveKo(ko.number, e)}
                              title={t('nodes.deviceBlock.hidePin')}
                              className="p-0.5 rounded text-slate-500 hover:text-red-400 hover:bg-red-500/10 opacity-30 group-hover:opacity-100 transition-opacity shrink-0"
                            >
                              <X className="w-3 h-3" />
                            </button>

                            {ko.flags.transmit && (
                              <button
                                type="button"
                                onClick={(e) => handleTestKo(ko, e)}
                                title={`Telegramm senden (Test #${ko.number})`}
                                className={`p-0.5 rounded text-[10px] font-mono flex items-center gap-0.5 transition-colors ${
                                  isTriggered
                                    ? 'bg-amber-500 text-slate-950 font-bold'
                                    : 'bg-slate-800 text-amber-400 border border-amber-500/30 hover:bg-amber-500/20'
                                }`}
                              >
                                <Zap className="w-2.5 h-2.5" />
                              </button>
                            )}
                          </div>

                          {/* Kompakte einzeilige Output-Zeile */}
                          <div className="flex items-center justify-end gap-1.5 min-w-0 flex-1 text-right pr-1">
                            {ko.group_addresses?.slice(0, 1).map((ga) => (
                              <span
                                key={ga}
                                className="text-[9px] font-mono font-bold px-1 py-0.2 rounded bg-amber-950 text-amber-300 border border-amber-700/80 inline-flex items-center gap-0.5 shrink-0"
                              >
                                <Tag className="w-2 h-2 text-amber-400" />
                                {ga}
                              </span>
                            ))}
                            {ko.group_addresses && ko.group_addresses.length > 1 && (
                              <span className="text-[9px] font-mono text-amber-400 shrink-0">
                                +{ko.group_addresses.length - 1}
                              </span>
                            )}
                            <span className="text-[11px] font-medium text-slate-100 truncate">
                              {koFnText}
                            </span>
                            <span className="font-mono text-[9px] font-bold text-amber-400 bg-amber-950/80 px-1 py-0.2 rounded border border-amber-800/60 shrink-0">
                              #{ko.number}
                            </span>
                          </div>

                          {/* PROMINENT BLUEPRINT PIN HANDLE (RIGHT EDGE) MIT ERWEITERTER FANGZONE */}
                          <Handle
                            type="source"
                            position={Position.Right}
                            id={`ko-${ko.number}`}
                            style={{ right: -7, top: '50%', transform: 'translateY(-50%)' }}
                            className="!w-3.5 !h-3.5 !bg-amber-400 !border-2 !border-slate-950 shadow-[0_0_8px_rgba(251,191,36,0.9)] hover:!scale-125 !cursor-crosshair transition-transform z-20 after:content-[''] after:absolute after:-inset-2.5 after:pointer-events-auto"
                            title={`Ausgang #${ko.number} (${ko.dpt ? `DPT ${ko.dpt}` : 'DPT ?'}): ${koFnText}${ko.group_addresses?.length ? ` → [${ko.group_addresses.join(', ')}]` : ''}`}
                          />
                        </div>
                      )
                    })}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* Floating KO Picker Popover / Portal am Button (oberster z-Index) */}
      {isPickerOpen && pickerPos && createPortal(
        <div
          ref={popoverRef}
          style={{ top: pickerPos.top, left: pickerPos.left, width: 380 }}
          className="fixed z-[9999] nodrag nopan nowheel bg-slate-900/98 border-2 border-sky-500/60 rounded-xl shadow-2xl shadow-black/80 p-3 space-y-2.5 max-h-[440px] overflow-hidden flex flex-col backdrop-blur-md ring-4 ring-black/50"
          onClick={(e) => e.stopPropagation()}
          onWheel={(e) => e.stopPropagation()}
        >
          {/* Popover Header */}
          <div className="flex items-center justify-between border-b border-slate-800 pb-2">
            <div className="flex items-center gap-1.5">
              <Sparkles className="w-4 h-4 text-sky-400" />
              <span className="text-xs font-bold text-slate-100">{t('nodes.deviceBlock.addSelectedPins')}</span>
              <span className="text-[10px] font-mono text-slate-400 bg-slate-800 px-1.5 py-0.2 rounded">
                {t('nodes.deviceBlock.activeCount', { visible: visibleKos.length, total: kos.length })}
              </span>
            </div>
            <button
              type="button"
              onClick={() => setIsPickerOpen(false)}
              className="p-1 rounded text-slate-400 hover:text-slate-200 hover:bg-slate-800 transition-colors"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>

          {/* Search bar */}
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              placeholder={t('nodes.deviceBlock.searchKoPlaceholder')}
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              className="w-full pl-8 pr-3 py-1.5 bg-slate-950 border border-slate-700/80 rounded-lg text-xs text-slate-200 placeholder:text-slate-500 outline-none focus:border-sky-500 transition-colors"
              autoFocus
            />
          </div>

          {/* Filter Tabs & Channel Selector */}
          <div className="flex items-center justify-between gap-1 text-[10px]">
            <div className="flex items-center gap-1 bg-slate-950 p-0.5 rounded-lg border border-slate-800">
              <button
                type="button"
                onClick={() => setPickerFilter('all')}
                className={`px-2 py-0.5 rounded font-medium transition-all ${
                  pickerFilter === 'all'
                    ? 'bg-sky-500 text-slate-950 font-bold'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {t('nodes.deviceBlock.allCount', { count: kos.length })}
              </button>
              <button
                type="button"
                onClick={() => setPickerFilter('write')}
                className={`px-2 py-0.5 rounded font-medium transition-all ${
                  pickerFilter === 'write'
                    ? 'bg-sky-500 text-slate-950 font-bold'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {t('nodes.deviceBlock.inputsTitle')}
              </button>
              <button
                type="button"
                onClick={() => setPickerFilter('transmit')}
                className={`px-2 py-0.5 rounded font-medium transition-all ${
                  pickerFilter === 'transmit'
                    ? 'bg-sky-500 text-slate-950 font-bold'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {t('nodes.deviceBlock.outputsTitle')}
              </button>
              <button
                type="button"
                onClick={() => setPickerFilter('linked')}
                className={`px-2 py-0.5 rounded font-medium transition-all ${
                  pickerFilter === 'linked'
                    ? 'bg-sky-500 text-slate-950 font-bold'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {t('nodes.deviceBlock.withGa')}
              </button>
            </div>

            {/* Channel filter dropdown if device has multiple channels */}
            {distinctChannels.length > 1 && (
              <select
                value={selectedChannel}
                onChange={(e) => setSelectedChannel(e.target.value)}
                className="bg-slate-950 border border-slate-800 rounded px-1.5 py-0.5 text-[10px] text-slate-300 outline-none max-w-[120px] truncate"
              >
                <option value="all">{t('nodes.deviceBlock.allChannels')}</option>
                {distinctChannels.map((ch) => (
                  <option key={ch} value={ch}>
                    {ch}
                  </option>
                ))}
              </select>
            )}
          </div>

          {/* Quick Bulk Action Buttons */}
          <div className="flex items-center gap-1.5 pt-1 border-t border-slate-800/80">
            <button
              type="button"
              onClick={handleAddAllLinked}
              className="text-[9px] px-2 py-0.5 rounded bg-sky-500/10 text-sky-300 border border-sky-500/30 hover:bg-sky-500/20 font-medium transition-colors"
            >
              {t('nodes.deviceBlock.allActive')}
            </button>
            <button
              type="button"
              onClick={handleAddAll}
              className="text-[9px] px-2 py-0.5 rounded bg-slate-800 text-slate-300 border border-slate-700 hover:bg-slate-700 font-medium transition-colors"
            >
              {t('nodes.deviceBlock.all')}
            </button>
            <button
              type="button"
              onClick={handleClearAll}
              className="text-[9px] px-2 py-0.5 rounded bg-red-500/10 text-red-300 border border-red-500/20 hover:bg-red-500/20 font-medium ml-auto transition-colors"
            >
              {t('nodes.deviceBlock.clearPinsBtn')}
            </button>
          </div>

          {/* Scrollable KO List */}
          <div className="overflow-y-auto space-y-1 flex-1 pr-1 max-h-[220px] scrollbar-thin scrollbar-thumb-slate-700">
            {pickerKos.length === 0 ? (
              <div className="py-6 text-center text-slate-500 text-xs">
                Keine Kommunikationsobjekte gefunden
              </div>
            ) : (
              pickerKos.map((ko) => {
                const isAlreadyVisible = visibleKos.includes(ko.number)
                const direction = getKoDirection(ko)

                return (
                  <button
                    key={ko.number}
                    type="button"
                    disabled={isAlreadyVisible}
                    onClick={() => handleAddKo(ko.number)}
                    className={`w-full text-left p-2 rounded-lg border flex items-center justify-between gap-2 transition-all ${
                      isAlreadyVisible
                        ? 'bg-slate-950/60 border-slate-800/60 opacity-50 cursor-not-allowed'
                        : 'bg-slate-950 border-slate-800 hover:border-sky-500/60 hover:bg-sky-950/20 cursor-pointer'
                    }`}
                  >
                    <div className="flex items-center gap-2 min-w-0 flex-1">
                      <span
                        className={`text-[9px] font-mono px-1 py-0.2 rounded border shrink-0 flex items-center gap-0.5 ${
                          direction === 'input'
                            ? 'bg-sky-950 text-sky-400 border-sky-800/60'
                            : 'bg-amber-950 text-amber-400 border-amber-800/60'
                        }`}
                      >
                        {direction === 'input' ? (
                          <ArrowDownLeft className="w-2.5 h-2.5" />
                        ) : (
                          <ArrowUpRight className="w-2.5 h-2.5" />
                        )}
                        #{ko.number}
                      </span>

                      <div className="min-w-0 flex-1">
                        <div className="text-xs font-medium text-slate-200 truncate">
                          {ko.function_text || ko.name}
                          {ko.object_text && (
                            <span className="text-slate-500 font-mono text-[10px] ml-1">
                              ({ko.object_text})
                            </span>
                          )}
                        </div>

                        <div className="flex items-center gap-1 mt-0.5 flex-wrap">
                          {ko.dpt && (
                            <span className="text-[9px] font-mono text-slate-500">
                              DPT {ko.dpt}
                            </span>
                          )}
                          {ko.group_addresses?.map((ga) => (
                            <span
                              key={ga}
                              className="text-[9px] font-mono text-sky-400 bg-sky-950/80 px-1 py-0.2 rounded border border-sky-800/40"
                            >
                              {ga}
                            </span>
                          ))}
                        </div>
                      </div>
                    </div>

                    <div className="shrink-0">
                      {isAlreadyVisible ? (
                        <span className="text-[10px] font-medium text-emerald-400 flex items-center gap-0.5">
                          <Check className="w-3 h-3" />
                          <span>{t('nodes.deviceBlock.visibleStatus')}</span>
                        </span>
                      ) : (
                        <span className="text-[10px] font-semibold text-sky-400 flex items-center gap-0.5 bg-sky-500/10 px-2 py-0.5 rounded border border-sky-500/30">
                          <Plus className="w-3 h-3" />
                          <span>{t('nodes.deviceBlock.addBtn')}</span>
                        </span>
                      )}
                    </div>
                  </button>
                )
              })
            )}
          </div>
        </div>,
        document.body
      )}
    </div>
  )
}

export const KnxDeviceBlockNode = memo(KnxDeviceBlockNodeComponent)
