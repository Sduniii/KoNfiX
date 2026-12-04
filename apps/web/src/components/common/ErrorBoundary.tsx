import React, { Component, ErrorInfo, ReactNode } from 'react'
import { AlertTriangle, RotateCcw } from 'lucide-react'
import { useTranslation } from '../../i18n/I18nContext'

interface Props {
  children: ReactNode
  fallbackTitle?: string
}

interface InnerProps extends Props {
  defaultTitle: string
  description: string
  retryLabel: string
  reloadLabel: string
}

interface State {
  hasError: boolean
  error: Error | null
}

class ErrorBoundaryInner extends Component<InnerProps, State> {
  public state: State = {
    hasError: false,
    error: null,
  }

  public static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error }
  }

  public componentDidCatch(error: Error, errorInfo: ErrorInfo) {
    console.error('Uncaught component error:', error, errorInfo)
  }

  public render() {
    if (this.state.hasError) {
      return (
        <div className="flex-1 flex flex-col items-center justify-center p-8 bg-slate-950 text-slate-200 text-center select-none w-full h-full">
          <div className="max-w-md w-full bg-slate-900 border border-red-500/30 rounded-2xl p-6 shadow-2xl space-y-4">
            <div className="w-12 h-12 rounded-xl bg-red-500/10 border border-red-500/20 text-red-400 flex items-center justify-center mx-auto">
              <AlertTriangle className="w-6 h-6" />
            </div>
            <div>
              <h3 className="text-base font-bold text-slate-100">
                {this.props.fallbackTitle || this.props.defaultTitle}
              </h3>
              <p className="text-xs text-slate-400 mt-1">
                {this.props.description}
              </p>
            </div>
            {this.state.error && (
              <pre className="text-[11px] font-mono bg-slate-950 p-3 rounded-lg text-red-300/90 text-left overflow-x-auto border border-slate-800 max-h-32">
                {this.state.error.message || String(this.state.error)}
              </pre>
            )}
            <div className="pt-2 flex justify-center gap-3">
              <button
                onClick={() => this.setState({ hasError: false, error: null })}
                className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                <span>{this.props.retryLabel}</span>
              </button>
              <button
                onClick={() => window.location.reload()}
                className="px-4 py-2 rounded-lg bg-sky-600 hover:bg-sky-500 text-white text-xs font-semibold transition-colors cursor-pointer"
              >
                {this.props.reloadLabel}
              </button>
            </div>
          </div>
        </div>
      )
    }

    return this.props.children
  }
}

export const ErrorBoundary: React.FC<Props> = ({ children, fallbackTitle }) => {
  const { t } = useTranslation()
  return (
    <ErrorBoundaryInner
      fallbackTitle={fallbackTitle}
      defaultTitle={t('app.errorBoundaryDefaultTitle')}
      description={t('app.errorBoundaryDescription')}
      retryLabel={t('app.errorBoundaryRetry')}
      reloadLabel={t('app.errorBoundaryReload')}
    >
      {children}
    </ErrorBoundaryInner>
  )
}
