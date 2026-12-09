import { z } from 'zod'
import { useI18n } from 'vue-i18n'
import { useVisibleBackgroundPolling } from './useVisibleBackgroundPolling'

const versionSchema = z.object({ version: z.string() })

// sessionStorage key holding the version a reload has already been performed
// for. If the probe keeps reporting a different version after that reload
// (e.g. a proxy caching index.html), stop reloading and inform the user
// instead of looping.
const RELOADED_FOR_KEY = 'reloaded-for-version'

const CHECK_INTERVAL_MS = 60_000

/**
 * Detects a newer frontend deployment and reloads the page to pick it up.
 *
 * The running bundle embeds its build version (`__APP_VERSION__`); the static
 * server publishes the current one in `/version.json` (emitted by the same
 * build — see the appVersion plugin in vite.config.ts). Polls every minute
 * while the tab is visible (plus immediately on tab refocus); on mismatch it
 * reloads once per version. A reload that does not resolve the mismatch shows
 * a toast instead of looping.
 *
 * Uses a plain `fetch` (not `apiFetch`): the probe is public and must never
 * trigger the 401 → login-redirect interceptor.
 */
export function useVersionCheck() {
  const toast = useToast()
  const { t } = useI18n()
  let gaveUp = false

  async function check() {
    // The dev server has no version.json; nothing to compare against.
    if (import.meta.env.DEV || gaveUp) return

    const response = await fetch('/version.json', { cache: 'no-store' })
    if (!response.ok) {
      throw new Error(`version probe failed: HTTP ${response.status}`)
    }
    const { version } = versionSchema.parse(await response.json())
    if (version === __APP_VERSION__) return

    if (sessionStorage.getItem(RELOADED_FOR_KEY) === version) {
      gaveUp = true
      toast.add({
        description: t('errors.versionStale'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
      return
    }

    sessionStorage.setItem(RELOADED_FOR_KEY, version)
    window.location.reload()
  }

  useVisibleBackgroundPolling(check, CHECK_INTERVAL_MS)
}
