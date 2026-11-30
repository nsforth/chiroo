<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { apiFetch } from '../../api'
import { format, parseISO } from 'date-fns'
import { bannerListSchema, bannerRequestSchema, type Banner } from '../../types/banners'
import { BANNER_TOAST_ICONS, bannerToastOptions } from '../../utils/bannerToast'
import { useCsrf } from '../../composables/useCsrf'
import type { TableColumn } from '@nuxt/ui'
import BannerModal from '../../components/BannerModal.vue'
import BannerEditorModal from '../../components/admin/BannerEditorModal.vue'
import ModalConfirm from '../../components/ModalConfirm.vue'

definePage({ meta: { layout: 'admin' } })

const { t } = useI18n()
const toast = useToast()
const overlay = useOverlay()
const { csrf, headerName } = useCsrf()

const banners = ref<Banner[]>([])
const loading = ref(true)
const forbidden = ref(false)

async function load() {
  loading.value = true
  try {
    const data: unknown = await apiFetch('/api/admin/banners')
    const parsed = bannerListSchema.safeParse(data)
    if (!parsed.success) {
      toast.add({
        description: t('admin.banners.loadError'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
      return
    }
    banners.value = parsed.data.banners
    forbidden.value = false
  } catch (e) {
    const status = (e as { status?: number })?.status ?? (e as { statusCode?: number })?.statusCode
    if (status === 403) {
      forbidden.value = true
    } else {
      toast.add({
        description: t('admin.banners.loadError'),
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

function formatWindow(banner: Banner): string {
  if (!banner.startsAt && !banner.endsAt) return t('admin.banners.noLimit')
  return `${formatDate(banner.startsAt)} → ${formatDate(banner.endsAt)}`
}

function getRowId(row: Banner): string {
  return row.id
}

const columns = computed<TableColumn<Banner>[]>(() => [
  { accessorKey: 'title', header: t('admin.banners.colTitle') },
  { accessorKey: 'kind', header: t('admin.banners.colKind') },
  { accessorKey: 'icon', header: t('admin.banners.colIcon') },
  { accessorKey: 'link', header: t('admin.banners.link') },
  { accessorKey: 'window', header: t('admin.banners.colWindow') },
  { accessorKey: 'actions', header: t('admin.banners.colActions') },
])

const editor = overlay.create(BannerEditorModal)
const testModal = overlay.create(BannerModal)
const deleteConfirm = overlay.create(ModalConfirm, {
  props: {
    title: t('admin.banners.deleteConfirm.title'),
    description: t('admin.banners.deleteConfirm.desc'),
    color: 'error',
    confirmLabel: t('buttons.delete')
  }
})

async function openEditor(banner?: Banner) {
  const values = await editor.open(banner ? { banner } : {}).result
  if (!values) return
  try {
    const body = bannerRequestSchema.parse(values)
    if (banner) {
      await apiFetch(`/api/admin/banners/${banner.id}`, {
        method: 'PUT',
        headers: { [headerName]: csrf() },
        body
      })
      toast.add({
        description: t('admin.banners.saved'),
        icon: 'i-lucide-check'
      })
    } else {
      await apiFetch('/api/admin/banners', {
        method: 'POST',
        headers: { [headerName]: csrf() },
        body
      })
      toast.add({
        description: t('admin.banners.created'),
        icon: 'i-lucide-check'
      })
    }
    await load()
  } catch {
    toast.add({
      description: t('admin.banners.saveError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}

function testBanner(banner: Banner) {
  if (banner.kind === 'toast') {
    toast.add(bannerToastOptions(banner))
  } else {
    void testModal.open({ banner }).result
  }
}

async function deleteBanner(banner: Banner) {
  const confirmed = await deleteConfirm.open().result
  if (!confirmed) return
  try {
    await apiFetch(`/api/admin/banners/${banner.id}`, {
      method: 'DELETE',
      headers: { [headerName]: csrf() }
    })
    toast.add({
      description: t('admin.banners.deleted'),
      icon: 'i-lucide-trash'
    })
    await load()
  } catch {
    toast.add({
      description: t('admin.banners.deleteError'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  }
}
</script>

<template>
  <UDashboardPanel
    id="bannersPanel"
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
            {{ t('admin.votes.forbidden') }}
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
            :data="banners"
            :columns="columns"
            :get-row-id="getRowId"
            :empty="t('admin.banners.empty')"
          >
            <template #title-cell="{ row }">
              <span class="font-medium">{{ row.original.title }}</span>
            </template>
            <template #kind-cell="{ row }">
              <UBadge
                :color="row.original.kind === 'toast' ? 'secondary' : 'primary'"
                variant="soft"
                size="sm"
              >
                {{ row.original.kind === 'toast' ? t('admin.banners.toast') : t('admin.banners.modal') }}
              </UBadge>
            </template>
            <template #icon-cell="{ row }">
              <UIcon
                v-if="row.original.icon"
                :name="BANNER_TOAST_ICONS[row.original.icon]"
                class="size-4 text-muted"
              />
              <span
                v-else
                class="text-muted"
              >—</span>
            </template>
            <template #link-cell="{ row }">
              <span
                v-if="row.original.linkTitle ?? row.original.link"
                class="text-muted"
              >{{ row.original.linkTitle ?? row.original.link }}</span>
              <span
                v-else
                class="text-muted"
              >—</span>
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
                  :aria-label="t('admin.banners.edit')"
                  @click="openEditor(row.original)"
                />
                <UButton
                  icon="i-lucide-flask-conical"
                  color="neutral"
                  variant="ghost"
                  size="xs"
                  :aria-label="t('admin.banners.test')"
                  @click="testBanner(row.original)"
                />
                <UButton
                  icon="i-lucide-trash"
                  color="error"
                  variant="ghost"
                  size="xs"
                  :aria-label="t('buttons.delete')"
                  @click="deleteBanner(row.original)"
                />
              </div>
            </template>
          </UTable>
          <div class="flex">
            <UButton
              icon="i-lucide-circle-plus"
              :label="t('admin.banners.new')"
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
