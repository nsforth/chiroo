import { computed, reactive, ref } from 'vue'
import { useStorage } from '@vueuse/core'
import { apiFetch } from '../api'
import { bannerListSchema, type Banner } from '../types/banners'

const readIds = useStorage<string[]>('banners-read', [])
const shownModalIds = reactive(new Set<string>())
const shownToastIds = reactive(new Set<string>())

function isRead(id: string) {
  return readIds.value.includes(id)
}

function markRead(id: string) {
  if (!isRead(id)) {
    readIds.value = [...readIds.value, id]
  }
}

// Returns null on request/parse failure — callers must not treat that as
// "no banners exist" (it would wipe the read ids from localStorage).
async function fetchBanners(): Promise<Banner[] | null> {
  let data: unknown
  try {
    data = await apiFetch('/api/banners')
  } catch (error) {
    console.error('failed to load banners', error)
    return null
  }

  const parsed = bannerListSchema.safeParse(data)
  if (!parsed.success) {
    console.error('failed to parse banners response', parsed.error)
    return null
  }

  return parsed.data.banners
}

export function useToastBanners() {
  const banners = ref<Banner[]>([])

  async function load() {
    const data = await fetchBanners()
    if (data === null) return

    banners.value = data

    const ids = new Set(data.map((banner) => banner.id))
    const pruned = readIds.value.filter((id) => ids.has(id))
    if (pruned.length !== readIds.value.length) {
      readIds.value = pruned
    }
  }

  const toasts = computed(() =>
    banners.value.filter((banner) => banner.active && banner.kind === 'toast' && !isRead(banner.id)))

  return {
    load,
    toasts,
    markRead,
    isToastShown: (id: string) => shownToastIds.has(id),
    markToastShown: (id: string) => shownToastIds.add(id)
  }
}

export function useModalBanners() {
  const banners = ref<Banner[]>([])

  async function load() {
    const data = await fetchBanners()
    if (data === null) return
    banners.value = data
  }

  const modals = computed(() =>
    banners.value
      .filter((banner) => banner.active && banner.kind === 'modal' && !isRead(banner.id) && !shownModalIds.has(banner.id))
      .sort((a, b) => Date.parse(a.createdAt) - Date.parse(b.createdAt)))

  return {
    load,
    modals,
    markRead,
    markModalShown: (id: string) => shownModalIds.add(id)
  }
}
