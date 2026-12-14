<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
// Deep imports per component: importing from the '@unovis/vue' barrel pulls in
// every component, including the map ones (leaflet-map / topojson-map), which
// drag maplibre-gl (and its worker chunk) into the build even though no map
// is used. The per-component entry points keep the map code out of the graph.
import VisAxis from '@unovis/vue/components/axis'
import VisDonut from '@unovis/vue/components/donut'
import VisGroupedBar from '@unovis/vue/components/grouped-bar'
import VisLine from '@unovis/vue/components/line'
import VisStackedBar from '@unovis/vue/components/stacked-bar'
import VisSingleContainer from '@unovis/vue/containers/single-container'
import VisXYContainer from '@unovis/vue/containers/xy-container'
import { useStats, COLORS } from '../../composables/useStats'
import type { StatsUserEntry } from '../../types/stats'

definePage({ meta: { layout: 'admin' } })

const { t } = useI18n()
const {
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
} = useStats()

const fmtNum = (n: number) => n.toLocaleString()
const getRowId = (row: StatsUserEntry) => row.userId

const activityLegend = computed(() => [
  { color: COLORS.chats, label: t('admin.stats.legendChats') },
  { color: COLORS.scenarios, label: t('admin.stats.legendScenarios') }
])
const tokensLegend = computed(() => [
  { color: COLORS.tokens, label: t('admin.stats.legendTokens') }
])
const statusLegend = computed(() => [
  { color: COLORS.completed, label: t('admin.stats.legendCompleted') },
  { color: COLORS.failed, label: t('admin.stats.legendFailed') }
])
</script>
<template>
  <AdminPage
    :title="t('admin.title')"
    :subtitle="t('admin.nav.stats')"
    :forbidden="forbidden"
    panel-id="adminStatsPanel"
    :panel-ui="{ body: 'p-0 sm:p-0' }"
  >
    <div class="flex min-h-0 w-full flex-1 flex-col">
      <div class="flex shrink-0 flex-wrap items-end gap-3 px-4 pt-(--ui-header-height) sm:px-6">
        <div class="flex flex-col gap-1">
          <label
            class="text-xs text-muted"
            for="statsPeriod"
          >{{ t('admin.stats.period') }}</label>
          <USelect
            id="statsPeriod"
            v-model="periodPreset"
            :items="periodItems"
            size="sm"
            class="w-40"
            :disabled="loading"
            @update:model-value="onPeriodChange"
          />
        </div>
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
            :disabled="loading || periodPreset !== 'custom'"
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
            :disabled="loading || periodPreset !== 'custom'"
            @change="load"
          />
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

      <div class="min-h-0 flex-1 overflow-y-auto">
        <div class="flex flex-col gap-4 p-4 sm:p-6">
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
            class="flex flex-col gap-4 xl:grid xl:grid-cols-[minmax(0,8fr)_minmax(0,5fr)]"
          >
            <div class="grid min-w-0 gap-3 lg:grid-cols-2 xl:row-1">
              <StatCard>
                <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardUsers') }}</span>
                <span class="text-2xl font-semibold">{{ fmtNum(stats.users.total) }}</span>
                <div class="grid grid-cols-3 gap-2 border-t border-default pt-2">
                  <div class="flex flex-col gap-0.5">
                    <span class="text-xs text-muted">{{ t('admin.stats.statNew') }}</span>
                    <span class="text-sm font-medium">{{ fmtNum(stats.users.new) }}</span>
                  </div>
                  <div class="flex flex-col gap-0.5">
                    <span class="text-xs text-muted">{{ t('admin.stats.statActive') }}</span>
                    <span class="text-sm font-medium text-success">{{ fmtNum(stats.users.active) }}</span>
                  </div>
                  <div class="flex flex-col gap-0.5">
                    <span class="text-xs text-muted">{{ t('admin.stats.statInactive') }}</span>
                    <span class="text-sm font-medium">{{ fmtNum(stats.users.inactive) }}</span>
                  </div>
                </div>
              </StatCard>

              <StatCard>
                <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardActivity') }}</span>
                <div class="grid grid-cols-3 gap-2">
                  <div class="flex flex-col gap-0.5">
                    <span class="text-xs text-muted">{{ t('admin.stats.cardChats') }}</span>
                    <span class="text-2xl font-semibold">{{ fmtNum(stats.chats.total) }}</span>
                  </div>
                  <div class="flex flex-col gap-0.5">
                    <span class="text-xs text-muted">{{ t('admin.stats.cardScenarios') }}</span>
                    <span class="text-2xl font-semibold">{{ fmtNum(stats.scenarios.total) }}</span>
                    <span
                      class="text-xs"
                      :class="stats.scenarios.failed > 0 ? 'text-error' : 'text-muted'"
                    >
                      {{ t('admin.stats.subFailed') }}: {{ fmtNum(stats.scenarios.failed) }}
                    </span>
                  </div>
                  <div class="flex flex-col gap-0.5">
                    <span class="text-xs text-muted">{{ t('admin.stats.cardVotes') }}</span>
                    <span class="flex items-center gap-1.5 text-xl font-semibold text-success">
                      <UIcon
                        name="i-lucide-thumbs-up"
                        class="size-4"
                      />{{ fmtNum(stats.votes.up) }}
                    </span>
                    <span class="flex items-center gap-1.5 text-xl font-semibold text-error">
                      <UIcon
                        name="i-lucide-thumbs-down"
                        class="size-4"
                      />{{ fmtNum(stats.votes.down) }}
                    </span>
                  </div>
                </div>
              </StatCard>

              <StatCard>
                <template #header>
                  <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardTokens') }}</span>
                  <span class="text-xs text-muted">
                    {{ t('admin.stats.statTotal') }}:
                    <span class="font-medium">{{ fmtNum(stats.tokens.total) }}</span>
                  </span>
                </template>
                <div
                  v-if="tokenComposition"
                  class="flex flex-col gap-3 py-1"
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
                  <div class="grid gap-2 text-xs sm:grid-cols-3">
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
                      <!-- pl-3.5 aligns the value with the label text: dot (size-2) + gap (1.5) -->
                      <span class="pl-3.5 font-medium">{{ fmtNum(seg.value) }}</span>
                    </div>
                  </div>
                </div>
                <UEmpty
                  v-else
                  variant="naked"
                  size="md"
                  :description="t('admin.stats.noData')"
                  :ui="{ root: 'p-0 py-10' }"
                />
              </StatCard>

              <StatCard>
                <template #header>
                  <span class="text-xs text-muted uppercase">{{ t('admin.stats.kbGrowth') }}</span>
                  <span class="text-xs text-muted">
                    {{ t('admin.stats.statTotal') }}:
                    <span class="font-medium">{{ fmtNum(stats.documents.added) }}</span>
                  </span>
                </template>
                <div
                  v-if="kbRows.length > 0"
                  class="flex flex-col gap-2 py-1"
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
                    <div class="h-4 flex-1 overflow-hidden rounded-md bg-default/50">
                      <div
                        class="h-full rounded-md"
                        :style="{ width: `${kb.pct}%`, background: COLORS.chats }"
                      />
                    </div>
                    <span class="w-14 text-right text-xs text-muted">{{ fmtNum(kb.added) }}</span>
                  </div>
                </div>
                <UEmpty
                  v-else
                  variant="naked"
                  size="md"
                  :description="t('admin.stats.noData')"
                  :ui="{ root: 'p-0 py-10' }"
                />
              </StatCard>
            </div>

            <div class="grid min-w-0 gap-4 lg:grid-cols-2 xl:row-2">
              <StatCard>
                <template #header>
                  <span class="text-sm font-medium">{{ t('admin.stats.chartActivity') }}</span>
                  <ChartLegend :items="activityLegend" />
                </template>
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
                <UEmpty
                  v-else
                  variant="naked"
                  size="md"
                  :description="t('admin.stats.noData')"
                  :ui="{ root: 'p-0 py-10' }"
                />
              </StatCard>

              <StatCard>
                <template #header>
                  <span class="text-sm font-medium">{{ t('admin.stats.chartTokens') }}</span>
                  <ChartLegend :items="tokensLegend" />
                </template>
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
                <UEmpty
                  v-else
                  variant="naked"
                  size="md"
                  :description="t('admin.stats.noData')"
                  :ui="{ root: 'p-0 py-10' }"
                />
              </StatCard>

              <StatCard>
                <template #header>
                  <span class="text-sm font-medium">{{ t('admin.stats.chartChatsByScenario') }}</span>
                </template>
                <div
                  v-if="donutRows.length > 0"
                  class="flex items-start gap-4"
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
                      <span class="min-w-0 flex-1">
                        <ModelBadge
                          :model="s.scenario"
                          class="max-w-full"
                        />
                      </span>
                      <span class="ml-auto pl-2 text-muted">{{ fmtNum(s.count) }}</span>
                    </li>
                  </ul>
                </div>
                <UEmpty
                  v-else
                  variant="naked"
                  size="md"
                  :description="t('admin.stats.noData')"
                  :ui="{ root: 'p-0 py-10' }"
                />
              </StatCard>

              <StatCard>
                <template #header>
                  <span class="text-sm font-medium">{{ t('admin.stats.chartScenarioStatus') }}</span>
                  <ChartLegend :items="statusLegend" />
                </template>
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
                <UEmpty
                  v-else
                  variant="naked"
                  size="md"
                  :description="t('admin.stats.noData')"
                  :ui="{ root: 'p-0 py-10' }"
                />
              </StatCard>
            </div>

            <div class="xl:relative xl:col-2 xl:row-span-2 xl:min-h-[420px]">
              <div class="flex min-w-0 flex-col gap-2 xl:absolute xl:inset-0">
                <span class="text-sm font-medium">{{ t('admin.stats.perUserTitle') }}</span>
                <UTable
                  sticky="header"
                  :ui="{ root: 'xl:min-h-0 xl:flex-1', base: 'min-w-0 w-fit' }"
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
        </div>
      </div>
    </div>
  </AdminPage>
</template>