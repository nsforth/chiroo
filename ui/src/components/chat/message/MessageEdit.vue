<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UIMessage } from 'ai'

const props = defineProps<{
  message: UIMessage
  text: string
}>()

const emit = defineEmits<{
  save: [message: UIMessage, text: string]
  cancel: []
}>()

const editingText = ref(props.text)
const { t } = useI18n()
</script>

<template>
  <div class="flex flex-col gap-2 w-full">
    <UTextarea
      v-model="editingText"
      autofocus
      autoresize
      :rows="1"
      :maxrows="30"
      size="xl"
      variant="none"
      :ui="{ base: 'p-0' }"
    />

    <div class="flex gap-1.5 justify-end">
      <UButton
        size="sm"
        variant="soft"
        color="neutral"
        :label="t('buttons.cancel')"
        @click="emit('cancel')"
      />
      <UButton
        size="sm"
        :label="t('buttons.save')"
        :disabled="!editingText.trim() || editingText === text"
        @click="emit('save', message, editingText)"
      />
    </div>
  </div>
</template>
