<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { apiFetch } from '../../api'
import { format, parseISO } from 'date-fns'
import { suggestionListSchema, suggestionRequestSchema, type Suggestion } from '../../types/suggestions'
import { useCsrf } from '../../composables/useCsrf'
import type { TableColumn } from '@nuxt/ui'
import SuggestionEditorModal from '../../components/admin/SuggestionEditorModal.vue'
import ModalConfirm from '../../components/ModalConfirm.vue'

definePage({ meta: { layout: 'admin' } })

const { t } = useI18n()
const toast = useToast()
const overlay = useOverlay()
const { csrf, headerName } = useCsrf()

const suggestions = ref<Suggestion[]>([])
const loading = ref(true)
const forbidden = ref(false)

async function load() {
  loading.value = true
  try {
    const data: unknown = await apiFetch('/api/admin/suggestions')
    const parsed = suggestionListSchema.safeParse(data)
    if (!parsed.success) {
      toast.add({
        description: t('admin.suggestions.loadError'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
      return
    }
    suggestions.value = parsed.data.suggestions
    forbidden.value = false
  } catch (e) {
    const status = (e as { status?: number })?.status ?? (e as { statusCode?: number })?.statusCode
    if (status === 403) {
      forbidden.value = true
    } else {
      toast.add({
        description: t('admin.suggestions.loadError'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
    }
  } finally {
    loading.value = false
  }
}

onMounted(load)

function formatDate(rfc3339: string | null | undefined): string {
  if (!rfc3339) return '—'
  try { return format(parseISO(rfc3339), 'yyyy-MM-dd HH:mm') } catch { return rfc3339 }
}

function formatWindow(suggestion: Suggestion): string {
  if (!suggestion.startsAt && !suggestion.endsAt) return t('admin.suggestions.noLimit')
  return `${formatDate(suggestion.startsAt)} → ${formatDate(suggestion.endsAt)}`
}

function getRowId(row: Suggestion): string {
  return row.id
}

const columns = computed<TableColumn<Suggestion>[]>(() => [
  { accessorKey: 'title', header: t('admin.suggestions.colTitle') },
  { accessorKey: 'scenario', header: t('admin.suggestions.colScenario') },
  { accessorKey: 'enabled', header: t('admin.suggestions.colEnabled') },
  { accessorKey: 'window', header: t('admin.suggestions.colWindow') },
  { accessorKey: 'actions', header: t('admin.suggestions.colActions') },
])

const editor = overlay.create(SuggestionEditorModal)
const deleteConfirm = overlay.create(ModalConfirm, {
  props: {
    title: t('admin.suggestions.deleteConfirm.title'),
    description: t('admin.suggestions.deleteConfirm.desc'),
    color: 'error',
    confirmLabel: t('buttons.delete')
  }
})

async function openEditor(suggestion?: Suggestion) {
  const values = await editor.open(suggestion ? { suggestion } : {}).result
  if (!values) return
  try {
    const body = suggestionRequestSchema.parse(values)
    if (suggestion) {
      await apiFetch(`/api/admin/suggestions/${suggestion.id}`, {
        method: 'PUT',
        headers: { [headerName]: csrf() },
        body
      })
      toast.add({
        description: t('admin.suggestions.saved'),
        icon: 'i-lucide-check'
      })
    } else {
      await apiFetch('/api/admin/suggestions', {
        method: 'POST',
        headers: { [headerName]: csrf() },
        body
      })
      toast.add({
        description: t('admin.suggestions.created'),
        icon: 'i-lucide-check'
      })
    }
    await load()
  } catch {
    toast.add({
      description: t('admin.suggestions.saveError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}

async function deleteSuggestion(suggestion: Suggestion) {
  const confirmed = await deleteConfirm.open().result
  if (!confirmed) return
  try {
    await apiFetch(`/api/admin/suggestions/${suggestion.id}`, {
      method: 'DELETE',
      headers: { [headerName]: csrf() }
    })
    toast.add({
      description: t('admin.suggestions.deleted'),
      icon: 'i-lucide-trash'
    })
    await load()
  } catch {
    toast.add({
      description: t('admin.suggestions.deleteError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}
</script>

<template>
  <UDashboardPanel
    id="suggestionsPanel"
    class="min-h-0"
  >
    <template #header>
      <UDashboardNavbar
        class="absolute top-0 inset-x-0 border-b-0 z-10 backdrop-blur lg:backdrop-blur-none pointer-events-none sm:px-4"
        :ui="{ left: 'pointer-events-auto min-w-0', right: 'pointer-events-auto' }"
      >
        <template #left>
          <span class="text-lg font-semibold">{{ t('admin.title') }}</span>
        </template>
        <template #right>
          <UColorModeButton />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <UContainer class="flex-1 overflow-auto p-0 sm:p-0">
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

        <div
          v-else
          class="flex flex-col gap-4 p-4"
        >
          <UTable
            v-if="!loading"
            :data="suggestions"
            :columns="columns"
            :get-row-id="getRowId"
            :empty="t('admin.suggestions.empty')"
          >
            <template #title-cell="{ row }">
              <span class="font-medium">{{ row.original.title }}</span>
            </template>
            <template #scenario-cell="{ row }">
              <ModelBadge :model="row.original.scenario" />
            </template>
            <template #enabled-cell="{ row }">
              <UBadge
                :color="row.original.enabled ? 'success' : 'neutral'"
                variant="soft"
                size="sm"
              >
                {{ row.original.enabled ? t('admin.suggestions.on') : t('admin.suggestions.off') }}
              </UBadge>
            </template>
            <template #window-cell="{ row }">
              <span class="text-muted">{{ formatWindow(row.original) }}</span>
            </template>
            <template #actions-cell="{ row }">
              <div class="flex items-center gap-1">
                <UButton
                  icon="i-lucide-pencil"
                  color="neutral"
                  variant="ghost"
                  size="xs"
                  :aria-label="t('admin.suggestions.edit')"
                  @click="openEditor(row.original)"
                />
                <UButton
                  icon="i-lucide-trash"
                  color="error"
                  variant="ghost"
                  size="xs"
                  :aria-label="t('buttons.delete')"
                  @click="deleteSuggestion(row.original)"
                />
              </div>
            </template>
          </UTable>
          <div class="flex">
            <UButton
              icon="i-lucide-circle-plus"
              :label="t('admin.suggestions.new')"
              variant="soft"
              @click="openEditor()"
            />
          </div>
          <div
            v-if="loading"
            class="flex items-center justify-center py-10"
          >
            <UIcon
              name="i-lucide-loader-circle"
              class="size-6 animate-spin text-muted"
            />
          </div>
        </div>
      </UContainer>
    </template>
  </UDashboardPanel>
</template>
