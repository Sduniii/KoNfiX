import { createContext, useContext } from 'react'

export type ToastVariant = 'info' | 'success' | 'warning' | 'error'

export interface ConfirmOptions {
  title?: string
  confirmLabel?: string
  cancelLabel?: string
  destructive?: boolean
}

export interface DialogContextValue {
  alert: (message: string, variant?: ToastVariant) => void
  confirm: (message: string, options?: ConfirmOptions) => Promise<boolean>
  toast: (message: string, variant?: ToastVariant) => void
}

const fallbackDialog: DialogContextValue = {
  alert: () => {},
  confirm: async () => true,
  toast: () => {},
}

export const DialogContext = createContext<DialogContextValue>(fallbackDialog)

export function useDialog(): DialogContextValue {
  return useContext(DialogContext)
}
