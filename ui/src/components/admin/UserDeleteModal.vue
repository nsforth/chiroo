<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'

const emit = defineEmits<{ close: [{ purgeChats: boolean } | undefined] }>()
const { t } = useI18n()

const purgeChats = ref(false)
</script>

<template>
  <UModal
    :title="t('admin.users.deleteConfirm.title')"
    :description="t('admin.users.deleteConfirm.desc')"
    :ui="{
      footer: 'flex-row-reverse justify-start'
    }"
    :close="false"
    :dismissible="false"
  >
    <template #body>
      <UCheckbox
        v-model="purgeChats"
        :label="t('admin.users.deletePurgeChats')"
      />
    </template>
    <template #footer>
      <UButton
        color="error"
        :label="t('buttons.delete')"
        @click="emit('close', { purgeChats })"
      />
      <UButton
        color="neutral"
        variant="ghost"
        :label="t('buttons.cancel')"
        @click="emit('close', undefined)"
      />
    </template>
  </UModal>
</template>
