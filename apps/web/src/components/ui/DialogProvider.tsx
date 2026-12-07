import React, { useCallback, useMemo, useRef, useState } from 'react'
import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-react'
import { useTranslation } from '../../i18n/I18nContext'
import {
  ConfirmOptions,
  DialogContext,
  DialogContextValue,
  ToastVariant,
} from './dialogContext'

interface ToastItem {
  id: number
  message: string
  variant: ToastVariant
}

interface PendingConfirm {
  message: string
  options?: ConfirmOptions
  resolve: (accepted: boolean) => void
}

export const DialogProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { t } = useTranslation()
  const [toasts, setToasts] = useState<ToastItem[]>([])
  const [confirmState, setConfirmState] = useState<PendingConfirm | null>(null)
  const nextToastIdRef = useRef(1)

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((item) => item.id !== id))
  }, [])

  const toast = useCallback(
    (message: string, variant: ToastVariant = 'error') => {
      const id = nextToastIdRef.current++
      setToasts((prev) => [...prev.slice(-4), { id, message, variant }])
      setTimeout(() => {
        dismissToast(id)
      }, 6000)
    },
    [dismissToast]
  )

  const alert = useCallback(
    (message: string, variant: ToastVariant = 'error') => {
      toast(message, variant)
    },
    [toast]
  )

  const confirm = useCallback((message: string, options?: ConfirmOptions) => {
    return new Promise<boolean>((resolve) => {
      setConfirmState((prev) => {
        if (prev) prev.resolve(false)
        return { message, options, resolve }
      })
    })
  }, [])

  const handleConfirmDecision = useCallback((accepted: boolean) => {
    setConfirmState((prev) => {
      if (prev) prev.resolve(accepted)
      return null
    })
  }, [])

  const value = useMemo<DialogContextValue>(
    () => ({ alert, confirm, toast }),
    [alert, confirm, toast]
  )

  return (
    <DialogContext.Provider value={value}>
      {children}

      {/* Non-blocking Toast Stack */}
      {toasts.length > 0 && (
        <div
          aria-live="polite"
          className="fixed bottom-4 right-4 z-[100] flex flex-col gap-2 max-w-md w-full pointer-events-none px-4 sm:px-0"
        >
          {toasts.map((item) => {
            const colorClass =
              item.variant === 'success'
                ? 'border-emerald-500/40 bg-emerald-950/95 text-emerald-100'
                : item.variant === 'warning'
                ? 'border-amber-500/40 bg-amber-950/95 text-amber-100'
                : item.variant === 'info'
                ? 'border-sky-500/40 bg-slate-900/95 text-slate-100'
                : 'border-rose-500/40 bg-rose-950/95 text-rose-100'

            const Icon =
              item.variant === 'success'
                ? CheckCircle2
                : item.variant === 'warning'
                ? AlertTriangle
                : item.variant === 'info'
                ? Info
                : XCircle

            return (
              <div
                key={item.id}
                role="status"
                className={`pointer-events-auto flex items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-xs shadow-2xl backdrop-blur ${colorClass}`}
              >
                <Icon className="w-4 h-4 shrink-0 mt-0.5" />
                <span className="flex-1 whitespace-pre-wrap leading-relaxed">{item.message}</span>
                <button
                  type="button"
                  onClick={() => dismissToast(item.id)}
                  className="p-0.5 rounded hover:bg-white/10 transition-colors shrink-0 cursor-pointer"
                  aria-label={t('common.close')}
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            )
          })}
        </div>
      )}

      {/* Confirmation Modal */}
      {confirmState && (
        <div
          role="dialog"
          aria-modal="true"
          className="fixed inset-0 z-[110] flex items-center justify-center p-4 bg-black/65 backdrop-blur-sm"
        >
          <div className="bg-slate-900 border border-slate-700 rounded-2xl w-full max-w-md shadow-2xl overflow-hidden text-slate-100">
            <div className="px-5 py-4 border-b border-slate-800 flex items-center gap-2.5 bg-slate-950/60">
              <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
              <h3 className="text-sm font-bold">
                {confirmState.options?.title || t('common.confirm')}
              </h3>
            </div>
            <div className="px-5 py-4 text-xs text-slate-300 whitespace-pre-wrap leading-relaxed">
              {confirmState.message}
            </div>
            <div className="px-5 py-3 border-t border-slate-800 bg-slate-950/40 flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={() => handleConfirmDecision(false)}
                className="px-3.5 py-1.5 rounded-lg text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 transition-colors cursor-pointer"
              >
                {confirmState.options?.cancelLabel || t('common.cancel')}
              </button>
              <button
                type="button"
                onClick={() => handleConfirmDecision(true)}
                className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold text-white transition-colors cursor-pointer ${
                  confirmState.options?.destructive
                    ? 'bg-rose-600 hover:bg-rose-500'
                    : 'bg-sky-600 hover:bg-sky-500'
                }`}
              >
                {confirmState.options?.confirmLabel || t('common.confirm')}
              </button>
            </div>
          </div>
        </div>
      )}
    </DialogContext.Provider>
  )
}
