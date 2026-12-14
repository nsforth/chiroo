import { computed } from 'vue'
import { z } from 'zod'
import { useColorMode, useStorage } from '@vueuse/core'
import { useI18n } from 'vue-i18n'

export const streamingStyleSchema = z.enum(['fade', 'typewriter', 'none'])
export type StreamingStyle = z.infer<typeof streamingStyleSchema>

const DEFAULT_STREAMING_STYLE: StreamingStyle = 'fade'

/**
 * Per-user settings, all persisted in localStorage.
 * - `locale` and `colorMode` were already synced to storage (App.vue / vueuse).
 * - `chatDetails` — show tools / reasoning / hidden rounds in the chat (default off).
 * - `streamingStyle` — streaming text effect (default `fade`).
 * Changes apply immediately; there is no explicit save.
 */
export function useUserSettings() {
  const { locale } = useI18n()
  const colorMode = useColorMode()
  const chatDetails = useStorage('chat-details', false)

  // localStorage may hold a stale/corrupted value — validate on read and
  // fall back to the default instead of crashing the stream renderer.
  const storedStyle = useStorage('streaming-style', DEFAULT_STREAMING_STYLE)
  const streamingStyle = computed<StreamingStyle>({
    get: () => streamingStyleSchema.safeParse(storedStyle.value).data ?? DEFAULT_STREAMING_STYLE,
    set: (value) => {
      storedStyle.value = value
    }
  })

  return { locale, colorMode, chatDetails, streamingStyle }
}
