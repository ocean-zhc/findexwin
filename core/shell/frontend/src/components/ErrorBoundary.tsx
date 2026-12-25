import { Component, type ErrorInfo, type ReactNode } from 'react'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { useI18n } from '@/i18n'

interface Props {
  children: ReactNode
}

interface State {
  hasError: boolean
  message: string
}

function ErrorFallback({
  message,
  onReload,
}: {
  message: string
  onReload: () => void
}) {
  const { t } = useI18n()
  return (
    <div className="flex min-h-screen items-center justify-center p-6">
      <GlassCard className="flex max-w-md flex-col gap-4 p-6">
        <div className="text-base font-semibold">{t('Something went wrong')}</div>
        {message && (
          <p className="rounded-xl bg-black/5 p-3 font-mono text-xs break-words opacity-80 dark:bg-white/10">
            {message}
          </p>
        )}
        <div className="flex justify-end">
          <GlassButton size="sm" onClick={onReload}>
            {t('Reload Interface')}
          </GlassButton>
        </div>
      </GlassCard>
    </div>
  )
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { hasError: false, message: '' }

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, message: error?.message || String(error) }
  }

  componentDidCatch(_error: Error, _info: ErrorInfo) {
    // Error details are displayed safely inside the fallback card.
  }

  render() {
    if (this.state.hasError) {
      return (
        <ErrorFallback
          message={this.state.message}
          onReload={() => {
            this.setState({ hasError: false, message: '' })
            window.location.reload()
          }}
        />
      )
    }
    return this.props.children
  }
}
