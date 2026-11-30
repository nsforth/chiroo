<script setup lang="ts">
import { onErrorCaptured, ref, shallowRef, watch } from 'vue'
import { MarkdownDocument } from '@comark/vue'
import { createSerializedMarkdownParser } from '@comark/vue/parse'

const props = defineProps<{
  value: string
}>()

const parser = createSerializedMarkdownParser({ plugins: [] })

const parsed = shallowRef<Awaited<ReturnType<typeof parser>> | undefined>(undefined)
const failed = ref(false)

watch(
  () => props.value,
  async (markdown) => {
    try {
      parsed.value = await parser(markdown)
      failed.value = false
    } catch (e) {
      console.warn('[comark] markdown parse failed, fallback to plain text', e, markdown.slice(0, 200))
      parsed.value = undefined
      failed.value = true
    }
  },
  { immediate: true }
)

onErrorCaptured((err, instance) => {
  const name = instance?.$?.type?.name || 'unknown'
  console.warn('[comark] markdown render failed, fallback to plain text', err, name, props.value.slice(0, 200))
  parsed.value = undefined
  failed.value = true
  return false
})
</script>

<template>
  <pre
    v-if="failed"
    class="m-0 whitespace-pre-wrap"
  >{{ value }}</pre>
  <Suspense v-else>
    <MarkdownDocument
      :value="parsed"
      class="*:first:mt-0 *:last:mb-0"
    />
    <template #fallback>
      <pre
        class="m-0 whitespace-pre-wrap"
      >{{ value }}</pre>
    </template>
  </Suspense>
</template>
