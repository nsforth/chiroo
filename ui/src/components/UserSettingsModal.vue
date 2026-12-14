<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { getLocales } from '../plugins/i18n'
import { useUserSettings, type StreamingStyle } from '../composables/useUserSettings'

const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const { locale, colorMode, chatDetails, streamingStyle } = useUserSettings()

const languageItems = computed(() => getLocales().map(({ code, name }) => ({ label: name, value: code })))

const themeItems = computed(() => ([
  { label: t('userMenu.light'), value: 'light' },
  { label: t('userMenu.dark'), value: 'dark' }
]))

const streamingItems = computed(() => ([
  { label: t('settings.streaming.fade'), value: 'fade' as StreamingStyle },
  { label: t('settings.streaming.typewriter'), value: 'typewriter' as StreamingStyle },
  { label: t('settings.streaming.none'), value: 'none' as StreamingStyle }
]))
</script>

<template>
  <UModal
    :title="t('settings.title')"
    class="max-w-105"
    :ui="{
      footer: 'flex-row-reverse justify-start'
    }"
  >
    <template #body>
      <div class="grid gap-4">
        <div class="flex items-center justify-between gap-4">
          <label
            for="settings-language"
            class="text-sm font-medium"
          >
            {{ t('settings.language') }}
          </label>
          <USelect
            id="settings-language"
            v-model="locale"
            :items="languageItems"
            size="sm"
            variant="outline"
            class="w-36"
          />
        </div>

        <div class="flex items-center justify-between gap-4">
          <label
            for="settings-theme"
            class="text-sm font-medium"
          >
            {{ t('settings.theme') }}
          </label>
          <USelect
            id="settings-theme"
            v-model="colorMode"
            :items="themeItems"
            size="sm"
            variant="outline"
            class="w-36"
          />
        </div>

        <div class="flex items-center justify-between gap-4">
          <label
            for="settings-chat-details"
            class="text-sm font-medium"
          >
            {{ t('settings.chatDetails') }}
          </label>
          <USwitch
            id="settings-chat-details"
            v-model="chatDetails"
            size="sm"
          />
        </div>

        <div class="flex items-center justify-between gap-4">
          <label
            for="settings-streaming-style"
            class="text-sm font-medium"
          >
            {{ t('settings.streamingStyle') }}
          </label>
          <USelect
            id="settings-streaming-style"
            v-model="streamingStyle"
            :items="streamingItems"
            size="sm"
            variant="outline"
            class="w-36"
          />
        </div>
      </div>
    </template>

    <template #footer>
      <UButton
        :label="t('buttons.ok')"
        @click="emit('close')"
      />
    </template>
  </UModal>
</template>
