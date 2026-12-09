<script setup lang="ts">
import { h, resolveComponent, ref, computed, onMounted, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { refDebounced } from '@vueuse/core'
import { apiFetch } from '../../api'
import { format, parseISO } from 'date-fns'
import { userPageSchema, type AdminUser, type SortOrder, type UserSortField } from '../../types/users'
import type { TableColumn } from '@nuxt/ui'

definePage({ meta: { layout: 'admin' } })

const UButton = resolveComponent('UButton')

const { t } = useI18n()
const toast = useToast()

const page = ref(1)
const pageSize = 25
const search = ref('')
const debouncedSearch = refDebounced(search, 400)
const sortBy = ref<UserSortField>('username')
const sortOrder = ref<SortOrder>('asc')

const items = ref<AdminUser[]>([])
const total = ref(0)
const loading = ref(true)
const forbidden = ref(false)

async function load() {
  loading.value = true
  try {
    const params = new URLSearchParams({
      page: String(page.value),
      pageSize: String(pageSize),
      sortBy: sortBy.value,
      sortOrder: sortOrder.value,
    })
    const q = debouncedSearch.value.trim()
    if (q) {
      params.set('q', q)
    }
    const data: unknown = await apiFetch(`/api/admin/users?${params.toString()}`)
    const parsed = userPageSchema.safeParse(data)
    if (!parsed.success) {
      toast.add({
        description: t('admin.users.loadError'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
      return
    }
    items.value = parsed.data.items
    total.value = parsed.data.total
    forbidden.value = false
  } catch (e) {
    const status = (e as { status?: number })?.status ?? (e as { statusCode?: number })?.statusCode
    if (status === 403) {
      forbidden.value = true
    } else {
      toast.add({
        description: t('admin.users.loadError'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
    }
  } finally {
    loading.value = false
  }
}

onMounted(load)

// A search or sort change invalidates the current page. Go back to page 1 —
// the pagination watcher below then loads — or load directly when already on
// page 1. Each user action triggers exactly one load path, so there is no
// double load and the reset page is always used, regardless of watcher order.
watch([debouncedSearch, sortBy, sortOrder], () => {
  if (page.value !== 1) {
    page.value = 1
  } else {
    void load()
  }
})

// Pagination: load the selected page.
watch(page, () => {
  void load()
})

function formatDate(rfc3339: string) {
  try { return format(parseISO(rfc3339), 'yyyy-MM-dd HH:mm') } catch { return rfc3339 }
}

function getRowId(row: AdminUser): string {
  return row.id
}

// Only updates the sort state; the filter watcher above resets the page and
// reloads.
function toggleSort(field: UserSortField) {
  if (sortBy.value === field) {
    sortOrder.value = sortOrder.value === 'asc' ? 'desc' : 'asc'
  } else {
    sortBy.value = field
    sortOrder.value = 'asc'
  }
}

const columns = computed<TableColumn<AdminUser>[]>(() => {
  // Read the sort refs inside the getter so the column definitions (and the
  // header icons) are rebuilt whenever the active sort changes.
  const activeField = sortBy.value
  const activeOrder = sortOrder.value

  // Only the actively sorted column shows an icon (direction arrow); the other
  // headers stay plain text to avoid visual noise. Headers are still buttons,
  // so every column remains sortable on click.
  const headerFor = (label: string, field: UserSortField) => () =>
    h(UButton, {
      color: 'neutral',
      variant: 'ghost',
      label,
      icon:
        activeField === field
          ? activeOrder === 'asc'
            ? 'i-lucide-arrow-up-narrow-wide'
            : 'i-lucide-arrow-down-wide-narrow'
          : undefined,
      class: '-mx-2.5',
      onClick: () => toggleSort(field),
    })

  return [
    { accessorKey: 'username', header: headerFor(t('admin.users.colUser'), 'username') },
    { accessorKey: 'email', header: headerFor(t('admin.users.colEmail'), 'email') },
    { accessorKey: 'ssoId', header: headerFor(t('admin.users.colSub'), 'ssoId') },
    { accessorKey: 'admin', header: headerFor(t('admin.users.colRole'), 'admin') },
    { accessorKey: 'createdAt', header: headerFor(t('admin.users.colCreated'), 'createdAt') },
    { accessorKey: 'lastLoginAt', header: headerFor(t('admin.users.colLastLogin'), 'lastLoginAt') },
  ]
})
</script>

<template>
  <AdminPage
    :title="t('admin.title')"
    :forbidden="forbidden"
    panel-id="adminPanel"
  >
    <UContainer class="flex-1 overflow-auto p-0 sm:p-0">
      <div class="flex flex-col gap-4 p-4">
        <div class="flex items-center justify-between gap-2">
          <UInput
            v-model="search"
            :placeholder="t('admin.users.searchPlaceholder')"
            icon="i-lucide-search"
            class="max-w-sm min-w-[12ch]"
          />
          <UButton
            size="xs"
            icon="i-lucide-refresh-cw"
            :loading="loading"
            :disabled="loading"
            @click="load"
          >
            {{ t('admin.users.refresh') }}
          </UButton>
        </div>

        <UTable
          v-if="!loading"
          :data="items"
          :columns="columns"
          :get-row-id="getRowId"
          :empty="t('admin.users.empty')"
        >
          <template #username-cell="{ row }">
            <div class="flex items-center gap-2.5">
              <UAvatar
                :src="row.original.avatarUrl || undefined"
                :alt="row.original.name || row.original.username"
                class="size-8 shrink-0"
              />
              <div class="flex min-w-0 flex-col leading-tight">
                <span class="truncate font-medium">{{ row.original.name || row.original.username }}</span>
                <span class="text-xs text-muted">@{{ row.original.username }}</span>
              </div>
            </div>
          </template>
          <template #email-cell="{ row }">
            <span
              v-if="row.original.email"
              class="text-muted"
            >{{ row.original.email }}</span>
            <span
              v-else
              class="text-muted"
            >—</span>
          </template>
          <template #ssoId-cell="{ row }">
            <span class="font-mono text-xs text-muted">{{ row.original.ssoId }}</span>
          </template>
          <template #admin-cell="{ row }">
            <UBadge
              :color="row.original.admin ? 'success' : 'neutral'"
              :icon="row.original.admin ? 'i-lucide-shield-check' : 'i-lucide-user'"
              variant="soft"
              size="sm"
            >
              {{ row.original.admin ? t('admin.users.admin') : t('admin.users.user') }}
            </UBadge>
          </template>
          <template #createdAt-cell="{ row }">
            <span class="text-muted">{{ formatDate(row.original.createdAt) }}</span>
          </template>
          <template #lastLoginAt-cell="{ row }">
            <span
              v-if="row.original.lastLoginAt"
              class="text-muted"
            >{{ formatDate(row.original.lastLoginAt) }}</span>
            <span
              v-else
              class="text-muted"
            >—</span>
          </template>
        </UTable>

        <div
          v-if="loading"
          class="flex items-center justify-center py-10"
        >
          <UIcon
            name="i-lucide-loader-circle"
            class="size-6 animate-spin text-muted"
          />
        </div>
        <div
          v-if="total > pageSize"
          class="flex justify-end"
        >
          <UPagination
            v-model:page="page"
            :total="total"
            :items-per-page="pageSize"
          />
        </div>
      </div>
    </UContainer>
  </AdminPage>
</template>
