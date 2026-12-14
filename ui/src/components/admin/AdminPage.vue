<script setup lang="ts">
import { useI18n } from 'vue-i18n'

defineProps<{
  title: string
  subtitle?: string
  forbidden?: boolean
  panelId?: string
  panelUi?: Record<string, string>
}>()

const { t } = useI18n()
</script>

<template>
  <UDashboardPanel
    :id="panelId"
    class="min-h-0"
    :ui="panelUi"
  >
    <template #header>
      <UDashboardNavbar
        class="absolute top-0 inset-x-0 border-b-0 z-10 backdrop-blur lg:backdrop-blur-none pointer-events-none"
        :ui="{ left: 'pointer-events-auto', right: 'pointer-events-auto' }"
      >
        <template #left>
          <span class="flex min-w-0 items-baseline gap-2 text-lg font-semibold">
            <span class="shrink-0">{{ title }}</span>
            <span
              v-if="subtitle"
              class="flex min-w-0 items-baseline gap-2 font-normal text-muted"
            >
              <span class="shrink-0">/</span>
              <span class="truncate">{{ subtitle }}</span>
            </span>
          </span>
        </template>
        <template #right>
          <slot name="right">
            <UColorModeButton />
          </slot>
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div
        v-if="forbidden"
        class="flex flex-1 flex-col items-center justify-center gap-2 p-8 text-center"
      >
        <UIcon
          name="i-lucide-shield-off"
          class="size-10 text-muted"
        />
        <p class="text-muted">
          {{ t('admin.forbidden') }}
        </p>
        <UButton
          to="/"
          variant="link"
          :label="t('buttons.backToHome')"
        />
      </div>
      <slot v-else />
    </template>
  </UDashboardPanel>
</template>