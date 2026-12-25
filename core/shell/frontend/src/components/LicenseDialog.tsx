import {
  BadgeCheck,
  Check,
  Copy,
  ExternalLink,
  Laptop,
  Lock,
  RefreshCw,
  Sparkles,
  X,
} from 'lucide-react'
import { useEffect, useState, type FormEvent } from 'react'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import { formatLicenseDate, formatTrialRemaining } from '@/lib/format'
import { canEscapeCloseOverlay } from '@/lib/keyboard'
import { appApi, licenseApi } from '@/lib/tauri'
import { glassPopoverSurfaceClassFor } from '@/lib/theme'
import type { AppearanceStyle, LicenseStatus } from '@/lib/types'

interface LicenseDialogProps {
  open: boolean
  dismissible: boolean
  status: LicenseStatus | null
  appearance: AppearanceStyle
  onClose: () => void
  onStatusChange: (next: LicenseStatus) => void
  onOpenSettings?: () => void
}

function mapLicenseError(raw: string, t: (key: string) => string): string {
  const code = raw.trim()
  if (code.includes('ACTIVATION_LIMIT_REACHED')) {
    return t('Activation limit reached (1/1). Deactivate this license on your other Mac first.')
  }
  if (code.includes('WRONG_PRODUCT')) {
    return t('This license key does not belong to Findex.')
  }
  if (code.includes('INVALID_LICENSE_KEY')) {
    return t('Invalid, expired, or revoked license key.')
  }
  if (code.includes('LICENSE_REVOKED')) {
    return t('License verification was revoked or refunded. Enter a valid key to continue.')
  }
  if (code.includes('LICENSE_TAMPERED')) {
    return t('Local license data was modified or copied from another Mac. Please activate again.')
  }
  if (code.includes('OFFLINE_GRACE_EXPIRED')) {
    return t('Offline grace expired. Connect to the internet to verify your license.')
  }
  if (code.includes('NETWORK_ERROR')) {
    return t('Unable to reach the license server. Please check your network and try again.')
  }
  return code
}

export function LicenseDialog({
  open,
  dismissible,
  status,
  appearance,
  onClose,
  onStatusChange,
  onOpenSettings,
}: LicenseDialogProps) {
  const { lang, t } = useI18n()
  const [keyInput, setKeyInput] = useState('')
  const [busy, setBusy] = useState(false)
  const [deactivatingId, setDeactivatingId] = useState<string | null>(null)
  const [confirmDeviceId, setConfirmDeviceId] = useState<string | null>(null)
  const [confirmDeactivateAll, setConfirmDeactivateAll] = useState(false)
  const [refreshing, setRefreshing] = useState(false)
  const [copied, setCopied] = useState(false)
  const [errorMsg, setErrorMsg] = useState<string | null>(null)

  useEffect(() => {
    if (!open) {
      setConfirmDeviceId(null)
      setConfirmDeactivateAll(false)
      setErrorMsg(null)
      return
    }
    if (status?.lastError) {
      setErrorMsg(mapLicenseError(status.lastError, t))
    } else {
      setErrorMsg(null)
    }
  }, [open, status?.lastError, t])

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

  if (!open || !status) return null

  const handleActivate = async (event?: FormEvent) => {
    event?.preventDefault()
    const trimmed = keyInput.trim()
    if (!trimmed) {
      setErrorMsg(t('Invalid, expired, or revoked license key.'))
      return
    }
    setBusy(true)
    setErrorMsg(null)
    try {
      const next = await licenseApi.activate(trimmed)
      onStatusChange(next)
      setKeyInput('')
      toast.success(t('License activated'))
    } catch (err) {
      setErrorMsg(mapLicenseError(String(err), t))
    } finally {
      setBusy(false)
    }
  }

  const handleDeactivateDevice = async (instanceId: string) => {
    setDeactivatingId(instanceId)
    setErrorMsg(null)
    try {
      const next = await licenseApi.deactivate(instanceId)
      setConfirmDeviceId(null)
      setConfirmDeactivateAll(false)
      onStatusChange(next)
      toast.success(t('Device deactivated'))
    } catch (err) {
      setErrorMsg(mapLicenseError(String(err), t))
    } finally {
      setDeactivatingId(null)
    }
  }

  const handleDeactivateAll = async () => {
    setDeactivatingId('__all__')
    setErrorMsg(null)
    try {
      const next = await licenseApi.deactivateAll()
      setConfirmDeviceId(null)
      setConfirmDeactivateAll(false)
      onStatusChange(next)
      toast.success(t('All devices deactivated'))
    } catch (err) {
      setErrorMsg(mapLicenseError(String(err), t))
    } finally {
      setDeactivatingId(null)
    }
  }

  const handleRefresh = async () => {
    setRefreshing(true)
    setErrorMsg(null)
    try {
      const next = await licenseApi.validate()
      onStatusChange(next)
      if (next.lastError) {
        setErrorMsg(mapLicenseError(next.lastError, t))
      }
    } catch (err) {
      setErrorMsg(mapLicenseError(String(err), t))
    } finally {
      setRefreshing(false)
    }
  }

  const handleCopyKey = () => {
    if (!status.key) return
    appApi
      .copyText(status.key)
      .then(() => {
        setCopied(true)
        toast.success(t('License key copied'))
        window.setTimeout(() => setCopied(false), 1600)
      })
      .catch(() => {})
  }

  const trialText = formatTrialRemaining(status.trialRemainingSecs, lang)
  const isActive = status.state === 'active'
  const isTrial = status.state === 'trial'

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
        aria-label={t('License')}
        className={`w-full max-w-[448px] rounded-[28px] border border-black/[0.08] p-6 shadow-[0_24px_64px_rgba(15,23,42,0.28)] backdrop-blur-2xl dark:border-white/[0.12] dark:shadow-[0_32px_72px_rgba(0,0,0,0.62)] ${glassPopoverSurfaceClassFor(appearance)}`}
      >
        {/* Header */}
        <div className="mb-5 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <h2 className="text-[20px] font-semibold tracking-tight">{t('License')}</h2>
            {status.environment === 'test' && (
              <span className="rounded-full border border-amber-500/30 bg-amber-500/14 px-2 py-0.5 text-[10px] font-semibold text-amber-800 dark:border-amber-400/30 dark:bg-amber-400/16 dark:text-amber-200">
                {t('Test Mode')}
              </span>
            )}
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

        {isActive ? (
          <div className="space-y-5">
            {/* Unlocked summary card (matches reference design) */}
            <div className="rounded-[20px] border border-black/[0.07] bg-white/55 px-4 py-3.5 dark:border-white/[0.10] dark:bg-white/[0.06]">
              <div className="flex items-center gap-3.5">
                <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-emerald-400/20 text-emerald-600 dark:bg-emerald-400/18 dark:text-emerald-300">
                  <BadgeCheck className="size-7 fill-emerald-500/20 stroke-[2.2]" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[16px] font-semibold leading-tight">
                      {t('All Features Unlocked')}
                    </span>
                    {status.productName && (
                      <span className="rounded-full bg-emerald-500/12 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-200">
                        {status.productName}
                      </span>
                    )}
                  </div>
                  {status.key && (
                    <div className="mt-1 flex items-center gap-1.5">
                      <span className="min-w-0 truncate font-mono text-[11.5px] opacity-70">
                        {status.key}
                      </span>
                      <button
                        type="button"
                        onClick={handleCopyKey}
                        aria-label={t('Copy license key')}
                        title={t('Copy license key')}
                        className="grid size-5 shrink-0 cursor-pointer place-items-center rounded-md opacity-60 transition-opacity hover:bg-black/8 hover:opacity-100 dark:hover:bg-white/12"
                      >
                        {copied ? <Check className="size-3 text-emerald-500" /> : <Copy className="size-3" />}
                      </button>
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  onClick={handleRefresh}
                  disabled={refreshing}
                  title={t('Refresh Status')}
                  aria-label={t('Refresh Status')}
                  className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border border-black/[0.06] bg-white/50 opacity-70 transition-all hover:bg-white/80 hover:opacity-100 disabled:opacity-40 dark:border-white/[0.10] dark:bg-white/[0.06] dark:hover:bg-white/[0.14]"
                >
                  <RefreshCw className={`size-3.5 ${refreshing ? 'animate-spin' : ''}`} />
                </button>
              </div>
              {status.offlineGrace && (
                <div className="mt-2.5 border-t border-black/[0.06] pt-2 text-[11px] text-amber-700 dark:border-white/[0.08] dark:text-amber-300">
                  {t('Offline grace mode · Will verify automatically when online')}
                </div>
              )}
            </div>

            {errorMsg && (
              <div className="rounded-2xl border border-red-500/25 bg-red-500/10 px-3.5 py-2 text-xs text-red-700 dark:text-red-200">
                {errorMsg}
              </div>
            )}

            {/* Activated devices section */}
            <div className="space-y-2.5">
              <div className="flex items-center justify-between px-1 text-xs">
                <span className="font-semibold opacity-85 tabular-nums">
                  {t('Activated Devices')} · {status.activationsUsed} / {status.activationsLimit}
                </span>
                {!confirmDeactivateAll ? (
                  <button
                    type="button"
                    disabled={deactivatingId !== null}
                    onClick={() => {
                      setConfirmDeviceId(null)
                      setConfirmDeactivateAll(true)
                    }}
                    className="cursor-pointer font-medium opacity-70 transition-opacity hover:opacity-100 disabled:opacity-40"
                  >
                    {t('Deactivate All')}
                  </button>
                ) : (
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => setConfirmDeactivateAll(false)}
                      className="cursor-pointer opacity-70 hover:opacity-100"
                    >
                      {t('Cancel')}
                    </button>
                    <button
                      type="button"
                      disabled={deactivatingId === '__all__'}
                      onClick={handleDeactivateAll}
                      className="cursor-pointer font-semibold text-red-600 hover:underline disabled:opacity-50 dark:text-red-400"
                    >
                      {deactivatingId === '__all__' ? t('Deactivating…') : t('Confirm Deactivate')}
                    </button>
                  </div>
                )}
              </div>

              {confirmDeactivateAll && (
                <div className="rounded-xl bg-red-500/10 px-3 py-1.5 text-[11px] text-red-700 dark:text-red-200">
                  {t('Confirm deactivating all devices?')}
                </div>
              )}

              <div className="divide-y divide-black/[0.06] overflow-hidden rounded-[20px] border border-black/[0.07] bg-white/55 dark:divide-white/[0.08] dark:border-white/[0.10] dark:bg-white/[0.06]">
                {status.devices.map((device) => {
                  const isConfirming = confirmDeviceId === device.instanceId
                  const isBusy = deactivatingId === device.instanceId
                  return (
                    <div key={device.instanceId} className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        <div className="relative grid size-9 shrink-0 place-items-center text-neutral-700 dark:text-white/80">
                          <Laptop className="size-5 stroke-[1.75]" />
                          {device.isCurrent && (
                            <span
                              aria-hidden="true"
                              className="absolute right-1 bottom-1 size-2.5 rounded-full bg-emerald-400 ring-2 ring-white/90 dark:ring-[#1f2937]"
                            />
                          )}
                        </div>
                        <div className="min-w-0 flex-1">
                          <div className="truncate text-[13.5px] font-semibold leading-snug">
                            {device.name}
                          </div>
                          <div className="mt-0.5 text-[11.5px] opacity-60">
                            {t('Activated %@', formatLicenseDate(device.activatedAt, lang))}
                          </div>
                        </div>
                        {!isConfirming && (
                          <button
                            type="button"
                            disabled={deactivatingId !== null}
                            onClick={() => {
                              setConfirmDeactivateAll(false)
                              setConfirmDeviceId(device.instanceId)
                            }}
                            className="shrink-0 cursor-pointer rounded-full border border-black/[0.08] bg-black/[0.06] px-3.5 py-1.5 text-xs font-semibold transition-colors hover:bg-black/[0.11] disabled:opacity-45 dark:border-white/[0.12] dark:bg-white/[0.11] dark:hover:bg-white/[0.18]"
                          >
                            {t('Deactivate')}
                          </button>
                        )}
                      </div>

                      {isConfirming && (
                        <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-black/[0.06] pt-2.5 text-[11.5px] dark:border-white/[0.08]">
                          <span className="opacity-80">
                            {t('Confirm deactivation to free this Mac seat?')}
                          </span>
                          <div className="flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() => setConfirmDeviceId(null)}
                              className="cursor-pointer rounded-full bg-black/[0.06] px-2.5 py-1 font-medium hover:bg-black/[0.12] dark:bg-white/[0.10] dark:hover:bg-white/[0.16]"
                            >
                              {t('Cancel')}
                            </button>
                            <button
                              type="button"
                              disabled={isBusy}
                              onClick={() => handleDeactivateDevice(device.instanceId)}
                              className="cursor-pointer rounded-full bg-red-500 px-3 py-1 font-semibold text-white hover:bg-red-600 disabled:opacity-55"
                            >
                              {isBusy ? t('Deactivating…') : t('Confirm Deactivate')}
                            </button>
                          </div>
                        </div>
                      )}
                    </div>
                  )
                })}
              </div>
            </div>
          </div>
        ) : (
          <form onSubmit={handleActivate} className="space-y-4">
            {/* Trial / Expired status banner */}
            <div
              className={`rounded-[20px] border px-4 py-3.5 ${
                isTrial
                  ? 'border-[#007aff]/20 bg-[#007aff]/10 dark:border-sky-400/25 dark:bg-sky-400/12'
                  : 'border-amber-500/28 bg-amber-500/12 dark:border-amber-400/28 dark:bg-amber-400/14'
              }`}
            >
              <div className="flex items-start gap-3">
                <span
                  className={`mt-0.5 grid size-10 shrink-0 place-items-center rounded-2xl ${
                    isTrial
                      ? 'bg-[#007aff]/15 text-[#0066e0] dark:bg-sky-400/20 dark:text-sky-200'
                      : 'bg-amber-500/20 text-amber-700 dark:bg-amber-400/22 dark:text-amber-200'
                  }`}
                >
                  {isTrial ? <Sparkles className="size-5" /> : <Lock className="size-5" />}
                </span>
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[15px] font-semibold">
                      {isTrial ? t('Free Trial') : t('Trial Ended')}
                    </span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10.5px] font-semibold tabular-nums ${
                        isTrial
                          ? 'bg-[#007aff]/14 text-[#0055cc] dark:bg-sky-400/20 dark:text-sky-100'
                          : 'bg-amber-500/20 text-amber-800 dark:bg-amber-400/22 dark:text-amber-100'
                      }`}
                    >
                      {trialText}
                    </span>
                  </div>
                  <p className="text-xs leading-relaxed opacity-80">
                    {isTrial
                      ? t('3-day full-feature free trial active. Activate a license key anytime for permanent access on 1 Mac (transferable).')
                      : t('Your 3-day free trial has ended. Enter a license key to unlock Findex (1 Mac per license, transferable by deactivating).')}
                  </p>
                </div>
              </div>
            </div>

            {/* Key input */}
            <div className="space-y-1.5">
              <label htmlFor="findex-license-key" className="block px-1 text-xs font-medium opacity-80">
                {t('License Key')}
              </label>
              <input
                id="findex-license-key"
                type="text"
                autoFocus
                autoComplete="off"
                spellCheck={false}
                value={keyInput}
                onChange={(e) => {
                  setKeyInput(e.target.value)
                  if (errorMsg) setErrorMsg(null)
                }}
                placeholder={t('Enter your license key…')}
                className="w-full rounded-2xl border border-black/[0.12] bg-white/75 px-3.5 py-2.5 font-mono text-[13px] outline-none placeholder:font-sans placeholder:opacity-45 focus:border-[#007aff]/60 focus:ring-2 focus:ring-[#007aff]/25 dark:border-white/[0.16] dark:bg-white/[0.08] dark:focus:border-sky-400/60 dark:focus:ring-sky-400/20"
              />
            </div>

            {errorMsg && (
              <div className="rounded-2xl border border-red-500/25 bg-red-500/10 px-3.5 py-2 text-xs leading-relaxed text-red-700 dark:text-red-200">
                {errorMsg}
              </div>
            )}

            <div className="flex flex-wrap items-center gap-2 pt-0.5">
              <GlassButton
                type="submit"
                size="md"
                material="tinted"
                disabled={busy || !keyInput.trim()}
                className="flex-1 justify-center bg-[#007aff] text-white hover:bg-[#006be0] dark:bg-[#0a84ff]"
              >
                {busy ? t('Activating…') : t('Activate License')}
              </GlassButton>
              <button
                type="button"
                onClick={() => licenseApi.openPurchasePage().catch(() => {})}
                className="inline-flex h-10 shrink-0 cursor-pointer items-center gap-1.5 rounded-full border border-black/[0.08] bg-white/60 px-4 text-xs font-semibold transition-colors hover:bg-white/85 dark:border-white/[0.14] dark:bg-white/[0.08] dark:hover:bg-white/[0.15]"
              >
                <span>{t('Buy License')}</span>
                <ExternalLink className="size-3 opacity-70" />
              </button>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-black/[0.06] pt-3 text-[11px] opacity-65 dark:border-white/[0.08]">
              <span className="truncate">{t('Current device: %@', status.currentDeviceName)}</span>
              {!dismissible && onOpenSettings && (
                <button
                  type="button"
                  onClick={onOpenSettings}
                  className="shrink-0 cursor-pointer font-medium hover:underline"
                >
                  {t('Settings…').replace('…', '')}
                </button>
              )}
            </div>
          </form>
        )}
      </div>
    </div>
  )
}
