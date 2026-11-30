<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Banner } from '../types/banners'

const props = defineProps<{
  open?: boolean
  banner: Banner
}>()

const emit = defineEmits<{ close: [dontShowAgain: boolean] }>()
const { t } = useI18n()
const dontShowAgain = ref(false)
</script>

<template>
  <UModal
    :open="props.open"
    :title="banner.title"
    :close="false"
    :dismissible="false"
    :ui="{ content: 'max-w-3xl', body: 'max-h-[70dvh] overscroll-contain' }"
  >
    <template #body>
      <PlainMarkdown :value="banner.body" />
    </template>

    <template #footer>
      <div class="flex w-full items-center justify-between gap-4">
        <UCheckbox
          v-model="dontShowAgain"
          :label="t('banners.dontShowAgain')"
        />
        <UButton
          :label="t('banners.ok')"
          @click="emit('close', dontShowAgain)"
        />
      </div>
    </template>
  </UModal>
</template>
