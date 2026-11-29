<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const props = defineProps<{
  title: string
  description: string
  color?: 'error' | 'warning' | 'info' | 'success'
  confirmLabel: string
}>()

const emit = defineEmits<{ close: [boolean] }>()
const { t } = useI18n()
</script>

<template>
  <UModal
    :title="title"
    :description="description"
    :ui="{
      footer: 'flex-row-reverse justify-start'
    }"
    :close="false"
    :dismissible="false"
  >
    <template #footer>
      <UButton
        :color="color"
        :label="props.confirmLabel"
        @click="emit('close', true)"
      />
      <UButton
        color="neutral"
        variant="ghost"
        :label="t('buttons.cancel')"
        @click="emit('close', false)"
      />
    </template>
  </UModal>
</template>
