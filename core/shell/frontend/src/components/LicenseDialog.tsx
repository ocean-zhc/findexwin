import { BadgeCheck, ExternalLink, FileText, Globe, X } from 'lucide-react'
import { useEffect } from 'react'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { useI18n } from '@/i18n'
import { canEscapeCloseOverlay } from '@/lib/keyboard'
import { appApi, isWindowsHost, licenseApi } from '@/lib/tauri'
import { glassPopoverSurfaceClassFor } from '@/lib/theme'
import type { AppearanceStyle, LicenseStatus } from '@/lib/types'

interface LicenseDialogProps {
  open: boolean
  dismissible: boolean
  status: LicenseStatus | null
  appearance: AppearanceStyle
  onClose: () => void
  onStatusChange?: (next: LicenseStatus) => void
  onOpenSettings?: () => void
}

export function LicenseDialog({
  open,
  dismissible,
  status,
  appearance,
  onClose,
}: LicenseDialogProps) {
  const { t } = useI18n()
  const win = isWindowsHost()
  const siteUrl = win ? 'https://findexmac.com/win' : 'https://findexmac.com/'
  const siteLabel = win ? 'findexmac.com/win' : 'findexmac.com'
  const repoUrl = win ? 'https://github.com/ocean-zhc/findexwin' : 'https://github.com/ocean-zhc/findexmac'
  const repoLabel = win ? 'ocean-zhc/findexwin' : 'ocean-zhc/findexmac'

  useEffect(() => {
    if (!open || !dismissible) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (
        event.key === 'Escape' &&
        canEscapeCloseOverlay({
          defaultPrevented: event.defaultPrevented,
          composing: false,
          isIme: event.isComposing || event.keyCode === 229,
          hasOpenPopup: Boolean(
            document.querySelector('[data-glass-popup][data-open], [role="listbox"], [role="menu"]'),
          ),
        })
      ) {
        event.preventDefault()
        onClose()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [dismissible, onClose, open])

  if (!open) return null

  return (
    <div
      data-license-overlay=""
      onMouseDown={(e) => {
        if (dismissible && e.target === e.currentTarget) onClose()
      }}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/28 p-4 backdrop-blur-[4px] dark:bg-black/52"
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t('Free & Open Source')}
        className={`w-full max-w-[448px] rounded-[28px] border border-black/[0.08] p-6 shadow-[0_24px_64px_rgba(15,23,42,0.28)] backdrop-blur-2xl dark:border-white/[0.12] dark:shadow-[0_32px_72px_rgba(0,0,0,0.62)] ${glassPopoverSurfaceClassFor(appearance)}`}
      >
        <div className="mb-5 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <h2 className="text-[20px] font-semibold tracking-tight">{t('Free & Open Source')}</h2>
            <span className="rounded-full border border-emerald-500/30 bg-emerald-500/14 px-2 py-0.5 text-[10px] font-semibold text-emerald-800 dark:border-emerald-400/30 dark:bg-emerald-400/16 dark:text-emerald-200">
              MIT
            </span>
          </div>
          {dismissible && (
            <button
              type="button"
              aria-label={t('Close')}
              title="Esc"
              onClick={onClose}
              className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border border-black/[0.06] bg-white/45 text-neutral-700 transition-[background-color,transform] hover:bg-white/75 active:scale-[0.96] dark:border-white/[0.12] dark:bg-white/[0.08] dark:text-white/80 dark:hover:bg-white/[0.15]"
            >
              <X className="size-3.5" />
            </button>
          )}
        </div>

        <div className="space-y-4">
          <div className="rounded-[20px] border border-black/[0.07] bg-white/55 px-4 py-4 dark:border-white/[0.10] dark:bg-white/[0.06]">
            <div className="flex items-center gap-3.5">
              <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-emerald-400/20 text-emerald-600 dark:bg-emerald-400/18 dark:text-emerald-300">
                <BadgeCheck className="size-7 fill-emerald-500/20 stroke-[2.2]" />
              </span>
              <div className="min-w-0 flex-1">
                <div className="text-[16px] font-semibold leading-tight">
                  {status?.productName || t('Findex Open Source (MIT)')}
                </div>
                <div className="mt-1 text-xs opacity-70">
                  {t('Permanently unlocked · No trial, no paywall, no license key')}
                </div>
              </div>
            </div>
          </div>

          <p className="px-1 text-[12.5px] leading-relaxed opacity-80">
            {t('Paid licensing and checkout are permanently closed. All search, OCR, semantic indexing, and preview features run free and locally under the MIT License.')}
          </p>

          <div className="space-y-2 rounded-[20px] border border-black/[0.07] bg-white/45 px-4 py-3 text-xs dark:border-white/[0.10] dark:bg-white/[0.05]">
            <div className="flex items-center justify-between gap-2">
              <span className="opacity-65">{t('Official Website')}</span>
              <span className="font-mono font-medium">{siteLabel}</span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="opacity-65">{t('Source Code')}</span>
              <span className="font-mono font-medium">{repoLabel}</span>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2 pt-1">
            <GlassButton
              size="sm"
              className="flex-1"
              icon={<Globe className="size-3.5" />}
              iconPosition="start"
              onClick={() => appApi.openUpdateDownload(siteUrl).catch(() => {})}
            >
              {t('Official Website')}
            </GlassButton>
            <GlassButton
              size="sm"
              className="flex-1"
              icon={<ExternalLink className="size-3.5" />}
              iconPosition="start"
              onClick={() => licenseApi.openPurchasePage().catch(() => {})}
              title={repoUrl}
            >
              {t('GitHub')}
            </GlassButton>
          </div>

          <div className="flex justify-center">
            <button
              type="button"
              onClick={() => appApi.openLicenses().catch(() => {})}
              className="inline-flex cursor-pointer items-center gap-1.5 text-[11.5px] opacity-65 transition-opacity hover:opacity-100"
            >
              <FileText className="size-3" />
              <span>{t('Open Source Licenses…')}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
