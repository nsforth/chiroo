<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { format, parseISO, subDays } from 'date-fns'
import {
  VisAxis,
  VisDonut,
  VisGroupedBar,
  VisLine,
  VisSingleContainer,
  VisStackedBar,
  VisXYContainer
} from '@unovis/vue'
import { apiFetch } from '../../api'
import {
  statsResponseSchema,
  type StatsResponse,
  type StatsScenarioCount,
  type StatsTimelinePoint,
  type StatsUserEntry
} from '../../types/stats'
import type { TableColumn } from '@nuxt/ui'

definePage({ meta: { layout: 'admin' } })

const { t } = useI18n()
const toast = useToast()

const COLORS = {
  chats: '#6366f1',
  scenarios: '#06b6d4',
  tokens: '#8b5cf6',
  completed: '#22c55e',
  failed: '#ef4444',
  prompt: '#6366f1',
  cached: '#f59e0b',
  completion: '#06b6d4'
}
const DONUT_PALETTE = [
  COLORS.chats,
  COLORS.scenarios,
  COLORS.tokens,
  COLORS.cached,
  COLORS.completed,
  COLORS.failed,
  '#ec4899',
  '#14b8a6'
]

const fromInput = ref(format(subDays(new Date(), 29), 'yyyy-MM-dd'))
const toInput = ref(format(new Date(), 'yyyy-MM-dd'))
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

const fmtNum = (n: number) => n.toLocaleString()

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
const statusTickFormat = computed(() => (tick: number) => {
  const row = statusData.value[Math.round(tick)]
  return row?.name ?? ''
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

const getRowId = (row: StatsUserEntry) => row.userId
</script>
<template>
  <UDashboardPanel
    id="adminStatsPanel"
    class="min-h-0"
  >
    <template #header>
      <UDashboardNavbar
        class="absolute top-0 inset-x-0 border-b-0 z-10 backdrop-blur lg:backdrop-blur-none pointer-events-none sm:px-4"
        :ui="{ left: 'pointer-events-auto min-w-0', right: 'pointer-events-auto' }"
      >
        <template #left>
          <span class="text-lg font-semibold">{{ t('admin.stats.title') }}</span>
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
          <div class="flex flex-wrap items-end gap-3">
            <div class="flex flex-col gap-1">
              <label
                class="text-xs text-muted"
                for="statsFrom"
              >{{ t('admin.stats.from') }}</label>
              <UInput
                id="statsFrom"
                v-model="fromInput"
                type="date"
                size="sm"
                class="w-40"
                :disabled="loading"
                @change="load"
              />
            </div>
            <div class="flex flex-col gap-1">
              <label
                class="text-xs text-muted"
                for="statsTo"
              >{{ t('admin.stats.to') }}</label>
              <UInput
                id="statsTo"
                v-model="toInput"
                type="date"
                size="sm"
                class="w-40"
                :disabled="loading"
                @change="load"
              />
            </div>
            <div class="flex gap-1.5">
              <UButton
                size="xs"
                variant="subtle"
                color="neutral"
                :disabled="loading"
                @click="setPreset(7)"
              >
                {{ t('admin.stats.preset7') }}
              </UButton>
              <UButton
                size="xs"
                variant="subtle"
                color="neutral"
                :disabled="loading"
                @click="setPreset(30)"
              >
                {{ t('admin.stats.preset30') }}
              </UButton>
              <UButton
                size="xs"
                variant="subtle"
                color="neutral"
                :disabled="loading"
                @click="setPreset(90)"
              >
                {{ t('admin.stats.preset90') }}
              </UButton>
            </div>
            <UButton
              size="xs"
              icon="i-lucide-refresh-cw"
              :loading="loading"
              :disabled="loading"
              @click="load"
            >
              {{ t('admin.stats.refresh') }}
            </UButton>
          </div>

          <div
            v-if="loading && !stats"
            class="flex items-center justify-center py-24"
          >
            <UIcon
              name="i-lucide-loader-circle"
              class="size-8 animate-spin text-muted"
            />
          </div>

          <div
            v-else-if="stats"
            :class="loading ? 'opacity-60 pointer-events-none' : ''"
            class="flex flex-col gap-4"
          >
            <div class="grid grid-cols-2 gap-3 sm:grid-cols-3">
              <div class="flex flex-col gap-1 rounded-lg bg-default/50 p-3 ring ring-default">
                <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardChats') }}</span>
                <span class="text-2xl font-semibold">{{ fmtNum(stats.chats.total) }}</span>
              </div>
              <div class="flex flex-col gap-1 rounded-lg bg-default/50 p-3 ring ring-default">
                <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardScenarios') }}</span>
                <span class="text-2xl font-semibold">{{ fmtNum(stats.scenarios.total) }}</span>
                <span
                  class="text-xs"
                  :class="stats.scenarios.failed > 0 ? 'text-error' : 'text-muted'"
                >
                  {{ t('admin.stats.subFailed') }}: {{ fmtNum(stats.scenarios.failed) }}
                </span>
              </div>
              <div class="flex flex-col gap-1 rounded-lg bg-default/50 p-3 ring ring-default">
                <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardUsers') }}</span>
                <span class="text-2xl font-semibold">{{ fmtNum(stats.users.total) }}</span>
                <div class="flex flex-col gap-0.5 text-xs text-muted">
                  <span>{{ t('admin.stats.statNew') }}: {{ fmtNum(stats.users.new) }}</span>
                  <span>{{ t('admin.stats.statActive') }}: {{ fmtNum(stats.users.active) }}</span>
                  <span>{{ t('admin.stats.statInactive') }}: {{ fmtNum(stats.users.inactive) }}</span>
                </div>
              </div>
              <div class="flex flex-col gap-1 rounded-lg bg-default/50 p-3 ring ring-default">
                <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardVotes') }}</span>
                <div class="flex items-center gap-3 text-xl font-semibold">
                  <span class="flex items-center gap-1 text-success">
                    <UIcon
                      name="i-lucide-thumbs-up"
                      class="size-4"
                    />{{ fmtNum(stats.votes.up) }}
                  </span>
                  <span class="flex items-center gap-1 text-error">
                    <UIcon
                      name="i-lucide-thumbs-down"
                      class="size-4"
                    />{{ fmtNum(stats.votes.down) }}
                  </span>
                </div>
              </div>
              <div class="col-span-2 flex flex-col gap-1 rounded-lg bg-default/50 p-3 ring ring-default">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardTokens') }}</span>
                  <span class="text-xs text-muted">
                    {{ t('admin.stats.statTotal') }}:
                    <span class="font-medium">{{ fmtNum(stats.tokens.total) }}</span>
                  </span>
                </div>
                <div
                  v-if="tokenComposition"
                  class="flex flex-col gap-3 py-2"
                >
                  <div class="flex h-8 w-full overflow-hidden rounded-md ring ring-default">
                    <div
                      v-for="seg in tokenComposition.segments"
                      :key="seg.key"
                      :style="{
                        width: `${(seg.value / tokenComposition.total) * 100}%`,
                        background: seg.color
                      }"
                      :title="`${seg.label}: ${fmtNum(seg.value)}`"
                    />
                  </div>
                  <div class="grid grid-cols-1 gap-2 text-xs sm:grid-cols-3">
                    <div
                      v-for="seg in tokenComposition.segments"
                      :key="seg.key"
                      class="flex flex-col gap-0.5"
                    >
                      <span class="flex items-center gap-1.5 text-muted">
                        <span
                          class="size-2 rounded-full"
                          :style="{ background: seg.color }"
                        />{{ seg.label }}
                      </span>
                      <span class="pl-3.5 font-medium">{{ fmtNum(seg.value) }}</span>
                    </div>
                  </div>
                </div>
                <p
                  v-else
                  class="text-xs text-muted"
                >
                  {{ t('admin.stats.noData') }}
                </p>
              </div>
            </div>

            <div class="grid gap-4 lg:grid-cols-2">
              <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-sm font-medium">{{ t('admin.stats.chartActivity') }}</span>
                  <div class="flex items-center gap-3 text-xs text-muted">
                    <span class="flex items-center gap-1">
                      <span
                        class="size-2 rounded-full"
                        :style="{ background: COLORS.chats }"
                      />{{ t('admin.stats.legendChats') }}
                    </span>
                    <span class="flex items-center gap-1">
                      <span
                        class="size-2 rounded-full"
                        :style="{ background: COLORS.scenarios }"
                      />{{ t('admin.stats.legendScenarios') }}
                    </span>
                  </div>
                </div>
                <VisXYContainer
                  v-if="points.length > 0"
                  :data="points"
                  :height="240"
                  :x-domain="timeDomain"
                >
                  <VisLine
                    :x="xTime"
                    :y="activitySeries"
                    :color="[COLORS.chats, COLORS.scenarios]"
                  />
                  <VisAxis
                    type="x"
                    :tick-format="xTickFormat"
                  />
                  <VisAxis type="y" />
                </VisXYContainer>
                <p
                  v-else
                  class="py-10 text-center text-sm text-muted"
                >
                  {{ t('admin.stats.noData') }}
                </p>
              </div>

              <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-sm font-medium">{{ t('admin.stats.chartTokens') }}</span>
                  <div class="flex items-center gap-3 text-xs text-muted">
                    <span class="flex items-center gap-1">
                      <span
                        class="size-2 rounded-full"
                        :style="{ background: COLORS.tokens }"
                      />{{ t('admin.stats.legendTokens') }}
                    </span>
                  </div>
                </div>
                <VisXYContainer
                  v-if="points.length > 0"
                  :data="points"
                  :height="240"
                  :x-domain="timeDomain"
                >
                  <VisStackedBar
                    :x="xTime"
                    :y="tokensSeries"
                    :color="[COLORS.tokens]"
                    :bar-max-width="48"
                  />
                  <VisAxis
                    type="x"
                    :tick-format="xTickFormat"
                  />
                  <VisAxis type="y" />
                </VisXYContainer>
                <p
                  v-else
                  class="py-10 text-center text-sm text-muted"
                >
                  {{ t('admin.stats.noData') }}
                </p>
              </div>

              <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                <span class="text-sm font-medium">{{ t('admin.stats.chartChatsByScenario') }}</span>
                <div
                  v-if="donutRows.length > 0"
                  class="flex items-center gap-4"
                >
                  <div class="w-60 shrink-0">
                    <VisSingleContainer
                      :data="donutRows"
                      :width="240"
                      :height="220"
                    >
                      <VisDonut
                        :value="donutValue"
                        :color="donutColors"
                      />
                    </VisSingleContainer>
                  </div>
                  <ul class="flex min-w-0 flex-1 flex-col gap-1.5 text-xs">
                    <li
                      v-for="s in donutRows"
                      :key="s.scenario"
                      class="flex items-center gap-2"
                    >
                      <span
                        class="size-2 shrink-0 rounded-full"
                        :style="{ background: s.color }"
                      />
                      <span class="truncate">{{ s.scenario }}</span>
                      <span class="ml-auto pl-2 text-muted">{{ fmtNum(s.count) }}</span>
                    </li>
                  </ul>
                </div>
                <p
                  v-else
                  class="py-10 text-center text-sm text-muted"
                >
                  {{ t('admin.stats.noData') }}
                </p>
              </div>

              <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-sm font-medium">{{ t('admin.stats.chartScenarioStatus') }}</span>
                  <div class="flex items-center gap-3 text-xs text-muted">
                    <span class="flex items-center gap-1">
                      <span
                        class="size-2 rounded-full"
                        :style="{ background: COLORS.completed }"
                      />{{ t('admin.stats.legendCompleted') }}
                    </span>
                    <span class="flex items-center gap-1">
                      <span
                        class="size-2 rounded-full"
                        :style="{ background: COLORS.failed }"
                      />{{ t('admin.stats.legendFailed') }}
                    </span>
                  </div>
                </div>
                <VisXYContainer
                  v-if="statusData.length > 0"
                  :data="statusData"
                  :height="240"
                  :x-domain="statusDomain"
                >
                  <VisGroupedBar
                    :x="statusX"
                    :y="statusSeries"
                    :color="[COLORS.completed, COLORS.failed]"
                  />
                  <VisAxis
                    type="x"
                    :tick-format="statusTickFormat"
                    :num-ticks="statusData.length"
                  />
                  <VisAxis type="y" />
                </VisXYContainer>
                <p
                  v-else
                  class="py-10 text-center text-sm text-muted"
                >
                  {{ t('admin.stats.noData') }}
                </p>
              </div>

              <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-sm font-medium">{{ t('admin.stats.chartKbGrowth') }}</span>
                  <span class="text-xs text-muted">
                    {{ t('admin.stats.statTotal') }}:
                    <span class="font-medium">{{ fmtNum(stats.documents.added) }}</span>
                  </span>
                </div>
                <div
                  v-if="kbRows.length > 0"
                  class="flex flex-col gap-2 py-2"
                >
                  <div
                    v-for="kb in kbRows"
                    :key="kb.kbId"
                    class="flex items-center gap-3"
                  >
                    <span
                      class="w-40 truncate text-xs"
                      :title="kb.kbName"
                    >{{ kb.kbName }}</span>
                    <div class="h-4 flex-1 overflow-hidden rounded bg-default/60">
                      <div
                        class="h-full rounded"
                        :style="{ width: `${kb.pct}%`, background: COLORS.chats }"
                      />
                    </div>
                    <span class="w-14 text-right text-xs text-muted">{{ fmtNum(kb.added) }}</span>
                  </div>
                </div>
                <p
                  v-else
                  class="py-10 text-center text-sm text-muted"
                >
                  {{ t('admin.stats.noData') }}
                </p>
              </div>
            </div>

            <div class="flex flex-col gap-2">
              <span class="text-sm font-medium">{{ t('admin.stats.perUserTitle') }}</span>
              <UTable
                :data="stats.perUser"
                :columns="perUserColumns"
                :get-row-id="getRowId"
                :empty="t('admin.stats.empty')"
              >
                <template #username-cell="{ row }">
                  <div class="flex min-w-0 flex-col leading-tight">
                    <span class="truncate font-medium">{{ row.original.name || row.original.username }}</span>
                    <span class="text-xs text-muted">@{{ row.original.username }}</span>
                  </div>
                </template>
                <template #chats-cell="{ row }">
                  {{ fmtNum(row.original.chats) }}
                </template>
                <template #scenarios-cell="{ row }">
                  {{ fmtNum(row.original.scenarios) }}
                </template>
                <template #promptTokens-cell="{ row }">
                  {{ fmtNum(row.original.promptTokens) }}
                </template>
                <template #completionTokens-cell="{ row }">
                  {{ fmtNum(row.original.completionTokens) }}
                </template>
                <template #cachedPromptTokens-cell="{ row }">
                  {{ fmtNum(row.original.cachedPromptTokens) }}
                </template>
                <template #totalTokens-cell="{ row }">
                  {{ fmtNum(row.original.totalTokens) }}
                </template>
              </UTable>
            </div>
          </div>
        </div>
      </UContainer>
    </template>
  </UDashboardPanel>
</template>
