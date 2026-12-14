<script setup lang="ts">
import { computed, onErrorCaptured, ref, shallowRef } from 'vue'
import { watchThrottled } from '@vueuse/core'
import { MarkdownDocument } from '@comark/vue'
import { createSerializedMarkdownParser } from '@comark/vue/parse'
import shiki from '@comark/plugin-shiki'
import { fade, typewriter } from 'comark/effects'
import { useUserSettings } from '../../composables/useUserSettings'
import html from '@shikijs/langs/html'
import css from '@shikijs/langs/css'
import python from '@shikijs/langs/python'
import sql from '@shikijs/langs/sql'
import go from '@shikijs/langs/go'
import rust from '@shikijs/langs/rust'
import java from '@shikijs/langs/java'
import c from '@shikijs/langs/c'
import cpp from '@shikijs/langs/cpp'
import ruby from '@shikijs/langs/ruby'
import php from '@shikijs/langs/php'
import swift from '@shikijs/langs/swift'
import kotlin from '@shikijs/langs/kotlin'
import diff from '@shikijs/langs/diff'
import dockerfile from '@shikijs/langs/dockerfile'
import xml from '@shikijs/langs/xml'
import toml from '@shikijs/langs/toml'
import graphql from '@shikijs/langs/graphql'
import ChatMarkdownLink from './ChatMarkdownLink.vue'

const props = withDefaults(defineProps<{
  value: string
  streaming?: boolean
  highlight?: boolean
}>(), {
  streaming: false,
  highlight: false
})

const languages = [html, css, python, sql, go, rust, java, c, cpp, ruby, php, swift, kotlin, diff, dockerfile, xml, toml, graphql]

const parseLight = createSerializedMarkdownParser({ plugins: [] })
const parseHighlight = createSerializedMarkdownParser({ plugins: [shiki({ languages })] })

const { streamingStyle } = useUserSettings()

// The computed re-evaluates only when the setting changes, so the effect
// reference stays stable while the message streams: new words appear with the
// chosen effect, and the first render (history) shows text immediately —
// effects are a no-op when not streaming.
const effects = computed(() => {
  switch (streamingStyle.value) {
    case 'typewriter':
      return [typewriter()]
    case 'none':
      return []
    default:
      return [fade()]
  }
})

const parsed = shallowRef<Awaited<ReturnType<typeof parseLight>> | undefined>(undefined)
const failed = ref(false)

const PARSE_THROTTLE_MS = 50

watchThrottled(
  () => [props.value, props.streaming, props.highlight] as const,
  async ([markdown, streaming, highlight]) => {
    const parser = highlight && !streaming ? parseHighlight : parseLight
    try {
      parsed.value = await parser(markdown, { streaming })
      failed.value = false
    }
    catch (e) {
      console.warn('[comark] markdown parse failed, fallback to plain text', e, markdown.slice(0, 200))
      parsed.value = undefined
      failed.value = true
    }
  },
  { immediate: true, throttle: PARSE_THROTTLE_MS }
)

onErrorCaptured((err, instance) => {
  const name = instance?.$?.type?.name || 'unknown'
  console.warn('[comark] markdown render failed, fallback to plain text', err, name, props.value.slice(0, 200))
  parsed.value = undefined
  failed.value = true
  return false
})

const components = { a: ChatMarkdownLink }
</script>

<template>
  <pre
    v-if="failed"
    class="m-0 whitespace-pre-wrap"
  >{{ value }}</pre>
  <MarkdownDocument
    v-else
    :value="parsed"
    :components="components"
    :streaming="streaming"
    :effects="effects"
    class="*:first:mt-0 *:last:mb-0"
  />
</template>
