import React, { useState, useRef, useCallback, useEffect, memo } from 'react'
import {
  EdgeLabelRenderer,
  EdgeProps,
  getBezierPath,
  getSmoothStepPath,
} from '@xyflow/react'
import { X } from 'lucide-react'
import { useTranslation } from '../../../i18n'
import { useGaTelegrams } from '../../../services/useBusMonitor'
import { normalizeDpt } from '../../../utils/dptRegistry'

export type WireFocusState = 'normal' | 'incoming' | 'outgoing' | 'dimmed'

export interface KnxWireEdgeData {
  gaAddress?: string
  gaName?: string
  dpt?: string
  routingMode?: 'bezier' | 'orthogonal'
  focusState?: WireFocusState
  showLiveTelegrams?: boolean
  onDelete?: (edgeId: string) => void
  [key: string]: unknown
}

function getLiveValueBadgeClasses(valueFormatted: string, isFlashing: boolean): string {
  const norm = valueFormatted.trim().toLowerCase()
  const isOn = norm === '1' || norm === 'ein' || norm === 'on' || norm === 'true' || norm.startsWith('ein ') || norm.startsWith('on ')
  const isOff = norm === '0' || norm === 'aus' || norm === 'off' || norm === 'false' || norm.startsWith('aus ') || norm.startsWith('off ')

  if (isOn) {
    return isFlashing
      ? 'bg-emerald-500/30 text-emerald-200 border-emerald-400 shadow-sm shadow-emerald-500/40'
      : 'bg-emerald-950/80 text-emerald-300 border-emerald-700/60'
  }
  if (isOff) {
    return isFlashing
      ? 'bg-slate-700/90 text-slate-100 border-slate-400'
      : 'bg-slate-800/90 text-slate-400 border-slate-700/80'
  }
  return isFlashing
    ? 'bg-cyan-500/30 text-cyan-100 border-cyan-400 shadow-sm shadow-cyan-500/40'
    : 'bg-cyan-950/80 text-cyan-300 border-cyan-700/60'
}

function formatShortTime(ts: string): string {
  const match = ts.match(/\d{2}:\d{2}:\d{2}/)
  return match ? match[0] : ts
}

function formatTelegramTypeShort(telegramType: string): string {
  const lower = telegramType.toLowerCase()
  if (lower.includes('write')) return 'W'
  if (lower.includes('read')) return 'R'
  if (lower.includes('resp')) return 'Resp'
  return telegramType.slice(0, 4)
}

const getWireColor = (
  dpt?: string,
  isHovered?: boolean,
  isSelected?: boolean,
  focusState?: WireFocusState
) => {
  if (isSelected) return '#fbbf24' // Markiert / Ausgewählt: Warmgold / Bernstein
  if (isHovered) return '#ffffff'  // Hover: Reines Neon-Weiß mit maximalem Kontrast
  if (focusState === 'outgoing') return '#fbbf24' // Fokus Ausgang der selektierten Node
  if (focusState === 'incoming') return '#38bdf8' // Fokus Eingang der selektierten Node
  if (!dpt) return '#0284c7'
  const clean = dpt.replace(/^DPT\s+/i, '').trim()
  const norm = /^DPST-|^DPT-/i.test(clean) ? normalizeDpt(clean) : clean
  if (norm.startsWith('1.') || norm.startsWith('2.')) return '#10b981' // Bool / Schalten / Zwangsführung: Smaragdgrün
  if (norm.startsWith('3.') || norm.startsWith('5.')) return '#f59e0b' // Dimmen / Position: Bernstein
  if (norm.startsWith('9.')) return '#ec4899' // Float / Temperatur / Lux: Rose
  if (norm.startsWith('17.') || norm.startsWith('18.') || norm.startsWith('26.')) return '#a855f7' // Szene: Violett
  if (norm.startsWith('10.') || norm.startsWith('11.') || norm.startsWith('19.')) return '#06b6d4' // Uhrzeit / Datum: Cyan
  if (norm.startsWith('16.') || norm.startsWith('24.') || norm.startsWith('28.')) return '#14b8a6' // Text: Türkis
  if (
    norm.startsWith('232.') ||
    norm.startsWith('242.') ||
    norm.startsWith('251.') ||
    norm.startsWith('252.') ||
    norm.startsWith('253.') ||
    norm.startsWith('254.')
  ) {
    return '#d946ef' // Farbe (RGB / xyY / RGBW): Fuchsia
  }
  if (norm.startsWith('20.') || norm.startsWith('21.') || norm.startsWith('22.') || norm.startsWith('23.')) {
    return '#6366f1' // Status / Betriebsart / Bitfeld: Indigo
  }
  return '#0284c7'
}

export const KnxWireEdgeComponent: React.FC<EdgeProps> = ({
  id,
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  targetPosition,
  style = {},
  markerEnd,
  data,
  selected,
  animated,
}) => {
  const { t } = useTranslation()
  const [isHovered, setIsHovered] = useState(false)
  const hoverTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  const handleMouseEnter = useCallback(() => {
    if (hoverTimeoutRef.current) {
      clearTimeout(hoverTimeoutRef.current)
      hoverTimeoutRef.current = null
    }
    setIsHovered(true)
  }, [])

  const handleMouseLeave = useCallback(() => {
    if (hoverTimeoutRef.current) {
      clearTimeout(hoverTimeoutRef.current)
    }
    hoverTimeoutRef.current = setTimeout(() => {
      setIsHovered(false)
      hoverTimeoutRef.current = null
    }, 120) // 120ms Grace-Period für nahtlosen Übergang zwischen Linie und Badge
  }, [])

  useEffect(() => {
    return () => {
      if (hoverTimeoutRef.current) {
        clearTimeout(hoverTimeoutRef.current)
      }
    }
  }, [])

  const edgeData = data as KnxWireEdgeData | undefined
  const gaAddress = edgeData?.gaAddress
  const gaName = edgeData?.gaName
  const dpt = edgeData?.dpt
  const routingMode = edgeData?.routingMode ?? 'bezier'
  const focusState: WireFocusState = edgeData?.focusState ?? 'normal'
  const showLiveTelegrams = edgeData?.showLiveTelegrams ?? true
  const onDelete = edgeData?.onDelete

  const gaTelegrams = useGaTelegrams(gaAddress, showLiveTelegrams)
  const latestTelegram = gaTelegrams[0]

  const lastSeenIdRef = useRef<string | undefined>(latestTelegram?.id)
  const flashTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const [flashPulseKey, setFlashPulseKey] = useState(0)
  const [isFlashing, setIsFlashing] = useState(false)

  useEffect(() => {
    if (!showLiveTelegrams) {
      if (flashTimerRef.current) {
        clearTimeout(flashTimerRef.current)
        flashTimerRef.current = null
      }
      setIsFlashing(false)
      lastSeenIdRef.current = latestTelegram?.id
      return
    }
    if (latestTelegram?.id && latestTelegram.id !== lastSeenIdRef.current) {
      lastSeenIdRef.current = latestTelegram.id
      setFlashPulseKey((k) => k + 1)
      setIsFlashing(true)
      if (flashTimerRef.current) {
        clearTimeout(flashTimerRef.current)
      }
      flashTimerRef.current = setTimeout(() => {
        setIsFlashing(false)
        flashTimerRef.current = null
      }, 1400)
    } else if (!latestTelegram?.id) {
      lastSeenIdRef.current = undefined
    }
  }, [latestTelegram?.id, showLiveTelegrams])

  useEffect(() => {
    return () => {
      if (flashTimerRef.current) {
        clearTimeout(flashTimerRef.current)
      }
    }
  }, [])

  // n8n-Standard (Bezier) oder schaltplanartiges SmoothStep-Routing
  const [edgePath, labelX, labelY] =
    routingMode === 'orthogonal'
      ? getSmoothStepPath({
          sourceX,
          sourceY,
          sourcePosition,
          targetPosition,
          targetX,
          targetY,
          borderRadius: 12,
          offset: 24,
        })
      : getBezierPath({
          sourceX,
          sourceY,
          sourcePosition,
          targetPosition,
          targetX,
          targetY,
          curvature: 0.35,
        })

  const isFocused = focusState === 'incoming' || focusState === 'outgoing'
  const isDimmed = focusState === 'dimmed' && !selected && !isHovered
  const isHighlighted = Boolean(selected || isHovered || isFocused)
  const strokeColor = getWireColor(dpt, isHovered, selected, focusState)

  return (
    <>
      {/* Gruppierte SVG-Elemente mit gemeinsamem Hover-Management */}
      <g
        className="knx-wire-group cursor-pointer"
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
      >
        {/* Unsichtbarer breiterer Klick-/Hover-Pfad (24px) für komfortables Treffen */}
        <path
          d={edgePath}
          fill="none"
          stroke="transparent"
          strokeWidth={24}
          strokeLinecap="round"
          strokeLinejoin="round"
          className="cursor-pointer"
        />

        {/* Haupt-Leitungspfad: Reine Style-Transition (Geometrie 'd' aktualisiert latenzfrei mit 0ms) */}
        <path
          d={edgePath}
          fill="none"
          markerEnd={markerEnd}
          className="react-flow__edge-path pointer-events-none"
          style={{
            ...style,
            stroke: strokeColor,
            opacity: isDimmed ? 0.14 : 1,
            strokeWidth: selected || isFocused ? 3.5 : isHovered ? 3 : isFlashing && !isDimmed ? 2.75 : isDimmed ? 1.5 : 2,
            strokeDasharray: animated ? '6 6' : undefined,
            filter:
              selected || focusState === 'outgoing'
                ? 'drop-shadow(0 0 6px rgba(251, 191, 36, 0.85))'
                : focusState === 'incoming'
                ? 'drop-shadow(0 0 6px rgba(56, 189, 248, 0.85))'
                : isHovered
                ? 'drop-shadow(0 0 7px rgba(255, 255, 255, 0.95))'
                : isFlashing && !isDimmed
                ? 'drop-shadow(0 0 8px rgba(56, 189, 248, 0.95))'
                : undefined,
            transition: 'stroke 0.15s ease, stroke-width 0.15s ease, opacity 0.15s ease, filter 0.15s ease',
          }}
        />

        {/* Kurzer Signal-Lichtpunkt beim Eintreffen eines neuen Telegramms */}
        {showLiveTelegrams && isFlashing && !isDimmed && (
          <circle
            key={flashPulseKey}
            r={4.5}
            fill="#ffffff"
            className="pointer-events-none"
            style={{ filter: 'drop-shadow(0 0 6px #38bdf8)' }}
          >
            <animateMotion dur="0.75s" repeatCount="1" fill="freeze" path={edgePath} />
            <animate attributeName="opacity" values="1;1;0" keyTimes="0;0.8;1" dur="0.8s" fill="freeze" />
          </circle>
        )}

        {/* n8n-Style Signal-Puls bei Simulation oder fokussiertem Node-Pfad */}
        {(animated || isFocused) && (
          <path
            d={edgePath}
            fill="none"
            stroke={
              selected || focusState === 'outgoing'
                ? '#fde68a'
                : isHovered
                ? '#ffffff'
                : '#38bdf8'
            }
            strokeWidth={3}
            strokeDasharray="8 24"
            strokeLinecap="round"
            className="pointer-events-none animate-pulse"
          />
        )}
      </g>

      {/* Kompaktes GA-Badge: Äußeres Div folgt Position mit 0ms Latenz, Inneres Div zoomt weich */}
      {gaAddress && (
        <EdgeLabelRenderer>
          <div
            style={{
              position: 'absolute',
              transform: `translate(-50%, -50%) translate3d(${labelX}px,${labelY}px, 0)`,
              transformOrigin: 'center center',
              zIndex: isHovered ? 60 : selected ? 50 : isFocused ? 30 : isFlashing ? 20 : 10,
              opacity: isDimmed ? 0.18 : 1,
              pointerEvents: isDimmed ? 'none' : 'all',
              transition: 'opacity 0.15s ease',
            }}
            onMouseEnter={handleMouseEnter}
            onMouseLeave={handleMouseLeave}
            className="nodrag nopan"
          >
            <div
              style={{
                transform:
                  selected || isHovered
                    ? 'scale(1.2)'
                    : isFocused
                    ? 'scale(1.12)'
                    : 'scale(1)',
                transformOrigin: 'center center',
                transition: 'transform 0.15s cubic-bezier(0.16, 1, 0.3, 1), box-shadow 0.15s ease, border-color 0.15s ease',
              }}
              className={`relative flex items-center justify-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-mono border select-none ${
                selected || focusState === 'outgoing'
                  ? 'bg-slate-900 text-amber-200 border-amber-400 shadow-md shadow-amber-500/30 ring-2 ring-amber-400/50 z-30'
                  : focusState === 'incoming'
                  ? 'bg-slate-900 text-sky-200 border-sky-400 shadow-md shadow-sky-500/30 ring-2 ring-sky-400/50 z-30'
                  : isHovered
                  ? 'bg-slate-900 text-white border-white shadow-md shadow-white/40 ring-2 ring-white/60 z-20'
                  : isFlashing && showLiveTelegrams
                  ? 'bg-slate-900 text-emerald-200 border-emerald-400 shadow-md shadow-emerald-500/30 ring-2 ring-emerald-400/60 z-20'
                  : 'bg-slate-900/95 text-slate-300 border-slate-700/80 shadow-sm shadow-black/40 z-10'
              }`}
              title={`KNX GA ${gaAddress}${gaName ? ` (${gaName})` : ''}${dpt ? ` [${dpt}]` : ''}${
                showLiveTelegrams && latestTelegram
                  ? ` — ${t('nodes.wire.latestValueTooltip', {
                      value: latestTelegram.value_formatted,
                      time: formatShortTime(latestTelegram.timestamp),
                      source: latestTelegram.source,
                    })}`
                  : ''
              } - [Del]`}
            >
              {/* Schwebendes Namens-Label oberhalb, ohne den Bezeichner zu verschieben */}
              {isHighlighted && gaName && (
                <div
                  className={`absolute -top-5 left-1/2 -translate-x-1/2 whitespace-nowrap px-1.5 py-0.2 rounded bg-slate-900/95 border text-[9px] font-sans shadow-md shadow-black/60 pointer-events-none select-none ${
                    selected || focusState === 'outgoing'
                      ? 'border-amber-700/60 text-amber-200'
                      : focusState === 'incoming'
                      ? 'border-sky-600/60 text-sky-200'
                      : 'border-slate-500 text-white shadow-white/20'
                  }`}
                >
                  {gaName}
                </div>
              )}

              {/* Ortsfester GA-Bezeichner */}
              <span
                className={`font-bold px-1 py-0.2 rounded border transition-colors ${
                  selected || focusState === 'outgoing'
                    ? 'text-amber-300 bg-amber-950/80 border-amber-700/50'
                    : focusState === 'incoming'
                    ? 'text-sky-300 bg-sky-950/80 border-sky-700/50'
                    : isHovered
                    ? 'text-white bg-slate-800 border-white/60'
                    : 'text-sky-400 bg-sky-950/80 border-sky-800/40'
                }`}
              >
                {gaAddress}
              </span>

              {/* Kompakter Live-Wert direkt im GA-Badge */}
              {showLiveTelegrams && latestTelegram && (
                <span
                  className={`inline-flex items-center gap-1 max-w-[76px] px-1.5 py-0.2 rounded-full border text-[9px] font-mono font-semibold leading-tight transition-colors ${getLiveValueBadgeClasses(
                    latestTelegram.value_formatted,
                    isFlashing
                  )}`}
                >
                  <span
                    className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                      isFlashing ? 'bg-emerald-300 animate-ping' : 'bg-current opacity-80'
                    }`}
                  />
                  <span className="truncate">{latestTelegram.value_formatted}</span>
                </span>
              )}

              {/* Mini-Verlauf der letzten 5 Telegramme beim Hover / Selektieren */}
              {showLiveTelegrams && (isHovered || selected) && gaTelegrams.length > 0 && (
                <div className="absolute top-full mt-1.5 left-1/2 -translate-x-1/2 min-w-[220px] max-w-[280px] rounded-xl bg-slate-950/95 border border-slate-700/90 shadow-2xl shadow-black/80 p-2 pointer-events-none select-none z-40">
                  <div className="flex items-center justify-between text-[9px] font-sans font-semibold uppercase tracking-wider text-slate-400 border-b border-slate-800 pb-1 mb-1">
                    <span>{t('nodes.wire.recentTelegramsTitle')}</span>
                    <span className="font-mono text-sky-400">({gaTelegrams.length})</span>
                  </div>
                  <div className="space-y-0.5">
                    {gaTelegrams.slice(0, 5).map((tg, idx) => (
                      <div
                        key={tg.id || `${tg.timestamp}-${idx}`}
                        className={`flex items-center justify-between gap-2 px-1.5 py-0.5 rounded text-[10px] font-mono ${
                          idx === 0 ? 'bg-slate-800/75 text-slate-100' : 'text-slate-300'
                        }`}
                      >
                        <span className="text-slate-500 shrink-0">{formatShortTime(tg.timestamp)}</span>
                        <span className="text-sky-400 shrink-0">{tg.source}</span>
                        <span className="text-[9px] px-1 rounded bg-slate-800 border border-slate-700/70 text-slate-300 shrink-0">
                          {formatTelegramTypeShort(tg.telegram_type)}
                        </span>
                        <span className="font-semibold text-emerald-300 truncate text-right ml-auto">
                          {tg.value_formatted}
                        </span>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* Schneller Lösch-Button als Corner-Pin oben rechts – belässt Bezeichner exakt im Zentrum */}
              {isHighlighted && onDelete && (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation()
                    e.preventDefault()
                    onDelete(id)
                  }}
                  title={t('nodes.wire.deleteTooltip')}
                  className="absolute -top-1.5 -right-1.5 w-4 h-4 rounded-full flex items-center justify-center bg-rose-600 hover:bg-rose-500 text-white shadow-md shadow-rose-950 transition-transform active:scale-90 cursor-pointer"
                >
                  <X className="w-2.5 h-2.5 stroke-[2.5]" />
                </button>
              )}
            </div>
          </div>
        </EdgeLabelRenderer>
      )}
    </>
  )
}

export const KnxWireEdge = memo(KnxWireEdgeComponent)

