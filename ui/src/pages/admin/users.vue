<script setup lang="ts">
import { h, resolveComponent, ref, computed, onMounted, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { refDebounced } from '@vueuse/core'
import { apiFetch } from '../../api'
import { format, parseISO } from 'date-fns'
import {
  userPageSchema,
  userCreateRequestSchema,
  userUpdateRequestSchema,
  type AdminUser,
  type SortOrder,
  type UserSortField,
} from '../../types/users'
import type { TableColumn } from '@nuxt/ui'
import { useCsrf } from '../../composables/useCsrf'
import UserEditorModal from '../../components/admin/UserEditorModal.vue'
import UserDeleteModal from '../../components/admin/UserDeleteModal.vue'
import ModalConfirm from '../../components/ModalConfirm.vue'

definePage({ meta: { layout: 'admin' } })

const UButton = resolveComponent('UButton')

const { t } = useI18n()
const toast = useToast()
const overlay = useOverlay()
const { csrf, headerName } = useCsrf()

const page = ref(1)
const pageSize = 15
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

watch([debouncedSearch, sortBy, sortOrder], () => {
  if (page.value !== 1) {
    page.value = 1
  } else {
    void load()
  }
})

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
    { accessorKey: 'actions', header: t('admin.users.colActions') },
  ]
})

// ── Create / edit ────────────────────────────────────────────────────────────

const editor = overlay.create(UserEditorModal)

async function openEditor(user?: AdminUser) {
  const values = await editor.open(user ? { user } : {}).result
  if (!values) return
  try {
    if (user) {
      const body = userUpdateRequestSchema.parse(values)
      await apiFetch(`/api/admin/users/${user.id}`, {
        method: 'PUT',
        headers: { [headerName]: csrf() },
        body
      })
      toast.add({
        description: t('admin.users.saved'),
        icon: 'i-lucide-check'
      })
    } else {
      const body = userCreateRequestSchema.parse(values)
      await apiFetch('/api/admin/users', {
        method: 'POST',
        headers: { [headerName]: csrf() },
        body
      })
      toast.add({
        description: t('admin.users.created'),
        icon: 'i-lucide-check'
      })
    }
    await load()
  } catch (e) {
    const status = (e as { status?: number })?.status ?? (e as { statusCode?: number })?.statusCode
    toast.add({
      description: status === 409 ? t('admin.users.conflictError') : t('admin.users.saveError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}

// ── Lock / unlock ────────────────────────────────────────────────────────────

const lockConfirm = overlay.create(ModalConfirm, {
  props: {
    title: t('admin.users.lockConfirm.title'),
    description: t('admin.users.lockConfirm.desc'),
    color: 'warning',
    confirmLabel: t('admin.users.lock')
  }
})

async function toggleLock(user: AdminUser) {
  if (user.locked) {
    await applyLock(user, false)
    return
  }
  const confirmed = await lockConfirm.open().result
  if (!confirmed) return
  await applyLock(user, true)
}

async function applyLock(user: AdminUser, locked: boolean) {
  try {
    await apiFetch(`/api/admin/users/${user.id}/locked`, {
      method: 'PATCH',
      headers: { [headerName]: csrf() },
      body: { locked }
    })
    toast.add({
      description: locked ? t('admin.users.lockedToast') : t('admin.users.unlockedToast'),
      icon: locked ? 'i-lucide-lock' : 'i-lucide-lock-open'
    })
    await load()
  } catch {
    toast.add({
      description: t('admin.users.lockError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}

// ── Delete ───────────────────────────────────────────────────────────────────

const deleteConfirm = overlay.create(UserDeleteModal)

async function deleteUser(user: AdminUser) {
  const result = await deleteConfirm.open().result
  if (!result) return
  const purgeChats = result.purgeChats
  try {
    const url = purgeChats
      ? `/api/admin/users/${user.id}?purgeChats=true`
      : `/api/admin/users/${user.id}`
    await apiFetch(url, {
      method: 'DELETE',
      headers: { [headerName]: csrf() }
    })
    toast.add({
      description: t('admin.users.deleted'),
      icon: 'i-lucide-trash'
    })
    await load()
  } catch {
    toast.add({
      description: t('admin.users.deleteError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}
</script>

<template>
  <AdminPage
    :title="t('admin.title')"
    :subtitle="t('admin.nav.users')"
    :forbidden="forbidden"
    panel-id="adminPanel"
    :panel-ui="{ body: 'p-0 sm:p-0' }"
  >
    <div class="flex min-h-0 w-full flex-1 flex-col">
      <div class="flex shrink-0 flex-wrap items-center gap-2 px-4 pt-(--ui-header-height) pb-4 sm:px-6">
        <UInput
          v-model="search"
          :placeholder="t('admin.users.searchPlaceholder')"
          icon="i-lucide-search"
          class="min-w-[12ch] flex-1 sm:flex-none sm:max-w-sm"
        />
        <div class="flex items-center gap-2">
          <UButton
            size="xs"
            icon="i-lucide-circle-plus"
            :label="t('admin.users.new')"
            variant="soft"
            @click="openEditor()"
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
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto">
        <div class="flex flex-col gap-4 p-4 sm:p-6">
          <UTable
            v-if="!loading"
            :ui="{ base: 'min-w-0 w-fit' }"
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
                  <span class="flex min-w-0 items-center gap-1.5 font-medium">
                    <span class="truncate">{{ row.original.name || row.original.username }}</span>
                    <UIcon
                      v-if="row.original.locked"
                      name="i-lucide-lock"
                      class="size-3.5 shrink-0 text-error"
                      :title="t('admin.users.locked')"
                    />
                  </span>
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
            <template #actions-cell="{ row }">
              <div class="flex items-center gap-1">
                <UButton
                  icon="i-lucide-pencil"
                  color="neutral"
                  variant="ghost"
                  size="xs"
                  :aria-label="t('admin.users.edit')"
                  :disabled="row.original.admin"
                  :title="row.original.admin ? t('admin.users.adminProtected') : undefined"
                  @click="openEditor(row.original)"
                />
                <UButton
                  :icon="row.original.locked ? 'i-lucide-lock-open' : 'i-lucide-lock'"
                  color="neutral"
                  variant="ghost"
                  size="xs"
                  :aria-label="row.original.locked ? t('admin.users.unlock') : t('admin.users.lock')"
                  :disabled="row.original.admin"
                  :title="row.original.admin ? t('admin.users.adminProtected') : undefined"
                  @click="toggleLock(row.original)"
                />
                <UButton
                  icon="i-lucide-trash"
                  color="error"
                  variant="ghost"
                  size="xs"
                  :aria-label="t('buttons.delete')"
                  :disabled="row.original.admin"
                  :title="row.original.admin ? t('admin.users.adminProtected') : undefined"
                  @click="deleteUser(row.original)"
                />
              </div>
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
            class="flex justify-start"
          >
            <UPagination
              v-model:page="page"
              :total="total"
              :items-per-page="pageSize"
            />
          </div>
        </div>
      </div>
    </div>
  </AdminPage>
</template>
