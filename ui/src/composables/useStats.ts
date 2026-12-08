import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { format, parseISO, subDays } from 'date-fns'
import { useToast } from '@nuxt/ui/composables'
import type { TableColumn } from '@nuxt/ui'
import { apiFetch } from '../api'
import { useModels } from './useModels'
import {
  statsResponseSchema,
  type StatsResponse,
  type StatsScenarioCount,
  type StatsTimelinePoint,
  type StatsUserEntry
} from '../types/stats'

export const COLORS = {
  chats: '#6366f1',
  scenarios: '#06b6d4',
  tokens: '#8b5cf6',
  completed: '#22c55e',
  failed: '#ef4444',
  prompt: '#6366f1',
  cached: '#f59e0b',
  completion: '#06b6d4'
}
export const DONUT_PALETTE = [
  COLORS.chats,
  COLORS.scenarios,
  COLORS.tokens,
  COLORS.cached,
  COLORS.completed,
  COLORS.failed,
  '#ec4899',
  '#14b8a6'
]

export function useStats() {
  const { t } = useI18n()
  const toast = useToast()
  const { models } = useModels()

  const fromInput = ref(format(subDays(new Date(), 29), 'yyyy-MM-dd'))
  const toInput = ref(format(new Date(), 'yyyy-MM-dd'))
  const periodPreset = ref<string>('30')
  const stats = ref<StatsResponse | null>(null)
  const loading = ref(false)
  const forbidden = ref(false)

  function toUtcBoundary(dateStr: string, endOfDay: boolean): string | null {
    const d = parseISO(dateStr)
    if (Number.isNaN(d.getTime())) return null
    const utcMidnight = Date.UTC(d.getFullYear(), d.getMonth(), d.getDate())
    return new Date(utcMidnight + (endOfDay ? 86_400_000 : 0)).toISOString()
  }

  async function load() {
    if (loading.value) return
    const from = toUtcBoundary(fromInput.value, false)
    const to = toUtcBoundary(toInput.value, true)
    if (!from || !to) {
      toast.add({
        description: t('admin.stats.invalidDate'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
      return
    }
    if (from >= to) {
      toast.add({
        description: t('admin.stats.invalidRange'),
        icon: 'i-lucide-alert-circle',
        color: 'error'
      })
      return
    }
    loading.value = true
    try {
      const data: unknown = await apiFetch(
        `/api/admin/stats?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`
      )
      const parsed = statsResponseSchema.safeParse(data)
      if (!parsed.success) {
        toast.add({
          description: t('admin.stats.loadError'),
          icon: 'i-lucide-alert-circle',
          color: 'error'
        })
        return
      }
      stats.value = parsed.data
      forbidden.value = false
    } catch (e) {
      const status = (e as { status?: number })?.status ?? (e as { statusCode?: number })?.statusCode
      if (status === 403) {
        forbidden.value = true
      } else {
        toast.add({
          description: t('admin.stats.loadError'),
          icon: 'i-lucide-alert-circle',
          color: 'error'
        })
      }
    } finally {
      loading.value = false
    }
  }

  onMounted(load)

  function setPreset(days: number) {
    const now = new Date()
    fromInput.value = format(subDays(now, days - 1), 'yyyy-MM-dd')
    toInput.value = format(now, 'yyyy-MM-dd')
    void load()
  }

  const periodItems = computed(() => [
    { label: t('admin.stats.preset7'), value: '7' },
    { label: t('admin.stats.preset30'), value: '30' },
    { label: t('admin.stats.preset90'), value: '90' },
    { label: t('admin.stats.presetCustom'), value: 'custom' }
  ])

  function onPeriodChange(value: string | null) {
    if (!value || value === 'custom') return
    const days = Number(value)
    if (Number.isInteger(days) && days > 0) setPreset(days)
  }

  const points = computed<StatsTimelinePoint[]>(() => stats.value?.timeline.points ?? [])
  const xTime = (d: StatsTimelinePoint) => parseISO(d.date).getTime()
  const activitySeries = computed(() => [
    (d: StatsTimelinePoint) => d.chats,
    (d: StatsTimelinePoint) => d.scenarios
  ])
  const tokensSeries = computed(() => [(d: StatsTimelinePoint) => d.tokens])

  const timeDomain = computed<[number, number] | undefined>(() => {
    const pts = points.value
    if (pts.length === 0) return undefined
    const t0 = xTime(pts[0])
    const tN = xTime(pts[pts.length - 1])
    const step = pts.length > 1 ? Math.max(tN - t0, 1) / (pts.length - 1) : 86_400_000
    return [t0 - step / 2, tN + step / 2]
  })

  const tickPattern = computed(() =>
    stats.value?.timeline.granularity === 'month' ? 'MM.yy' : 'dd.MM'
  )
  const xTickFormat = computed(() => (tick: number) => {
    try {
      return format(new Date(tick), tickPattern.value)
    } catch {
      return String(tick)
    }
  })

  const donutRows = computed(() =>
    (stats.value?.chats.byScenario ?? [])
      .filter((s) => s.count > 0)
      .map((s, i) => ({ ...s, color: DONUT_PALETTE[i % DONUT_PALETTE.length] }))
  )
  const donutValue = (d: StatsScenarioCount) => d.count
  const donutColors = computed(() => donutRows.value.map((s) => s.color))

  const statusData = computed(() =>
    (stats.value?.scenarios.byName ?? []).map((r, i) => ({ ...r, idx: i }))
  )
  const statusX = (d: { idx: number }) => d.idx
  const statusSeries = computed(() => [
    (d: { completed: number }) => d.completed,
    (d: { failed: number }) => d.failed
  ])
  const statusDomain = computed<[number, number] | undefined>(() => {
    const n = statusData.value.length
    return n > 0 ? [-0.5, n - 0.5] : undefined
  })
  const statusTickFormat = computed(() => {
    const labels = statusData.value.map(
      (r) => models.value.find((m) => m.value === r.name)?.label ?? r.name
    )
    return (tick: number) => labels[Math.round(tick)] ?? ''
  })

  const tokenComposition = computed(() => {
    const tk = stats.value?.tokens
    if (!tk) return null
    const promptNonCached = Math.max(tk.prompt - tk.cachedPrompt, 0)
    const total = promptNonCached + tk.cachedPrompt + tk.completion
    if (total === 0) return null
    return {
      segments: [
        {
          key: 'prompt',
          label: t('admin.stats.legendPrompt'),
          value: promptNonCached,
          color: COLORS.prompt
        },
        {
          key: 'cached',
          label: t('admin.stats.legendCached'),
          value: tk.cachedPrompt,
          color: COLORS.cached
        },
        {
          key: 'completion',
          label: t('admin.stats.legendCompletion'),
          value: tk.completion,
          color: COLORS.completion
        }
      ],
      total
    }
  })

  const kbRows = computed(() => {
    const rows = [...(stats.value?.documents.byKb ?? [])].sort((a, b) => b.added - a.added)
    const max = Math.max(1, ...rows.map((r) => r.added))
    return rows.map((r) => ({ ...r, pct: (r.added / max) * 100 }))
  })

  const perUserColumns = computed<TableColumn<StatsUserEntry>[]>(() => [
    { accessorKey: 'username', header: t('admin.stats.colUser') },
    { accessorKey: 'chats', header: t('admin.stats.colChats') },
    { accessorKey: 'scenarios', header: t('admin.stats.colScenarios') },
    { accessorKey: 'promptTokens', header: t('admin.stats.colPrompt') },
    { accessorKey: 'completionTokens', header: t('admin.stats.colCompletion') },
    { accessorKey: 'cachedPromptTokens', header: t('admin.stats.colCached') },
    { accessorKey: 'totalTokens', header: t('admin.stats.colTotal') }
  ])

  return {
    fromInput,
    toInput,
    periodPreset,
    periodItems,
    stats,
    loading,
    forbidden,
    load,
    onPeriodChange,
    points,
    xTime,
    timeDomain,
    xTickFormat,
    activitySeries,
    tokensSeries,
    donutRows,
    donutValue,
    donutColors,
    statusData,
    statusX,
    statusSeries,
    statusDomain,
    statusTickFormat,
    tokenComposition,
    kbRows,
    perUserColumns
  }
}