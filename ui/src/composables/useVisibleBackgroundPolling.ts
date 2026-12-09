import { onMounted, watch } from 'vue'
import { useDocumentVisibility, useIntervalFn } from '@vueuse/core'

interface Options {
  /** Run once on mount, but only while the document is visible. Default: true. */
  immediate?: boolean
  /** Run again as soon as the document becomes visible. Default: true. */
  reloadOnVisible?: boolean
}

/**
 * Background polling that only runs while the tab/window is active
 * (`document.visibilityState === 'visible'` — covers tab switches and
 * minimized/occluded windows).
 *
 * Errors from `fn` are caught and logged to the console only — they never
 * surface as toasts or unhandled rejections. That is the contract for
 * background requests: failures are console-only.
 *
 * A tick is skipped while the previous call is still in flight, so slow
 * responses cannot stack up requests.
 */
export function useVisibleBackgroundPolling(
  fn: () => Promise<unknown> | unknown,
  intervalMs: number,
  options: Options = {}
) {
  const { immediate = true, reloadOnVisible = true } = options
  const visibility = useDocumentVisibility()
  let inFlight = false

  async function run() {
    if (inFlight) return
    inFlight = true
    try {
      await fn()
    } catch (error) {
      console.error('background polling failed', error)
    } finally {
      inFlight = false
    }
  }

  useIntervalFn(() => {
    if (visibility.value !== 'visible') return
    void run()
  }, intervalMs)

  if (immediate) {
    onMounted(() => {
      if (visibility.value === 'visible') void run()
    })
  }

  if (reloadOnVisible) {
    watch(visibility, (value) => {
      if (value === 'visible') void run()
    })
  }
}
