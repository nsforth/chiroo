<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import {
  VisAxis,
  VisDonut,
  VisGroupedBar,
  VisLine,
  VisSingleContainer,
  VisStackedBar,
  VisXYContainer
} from '@unovis/vue'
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
</script>
<template>
  <UDashboardPanel
    id="adminStatsPanel"
    class="min-h-0"
    :ui="{ body: 'p-0 sm:p-0' }"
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
      <UContainer class="flex min-h-0 flex-1 flex-col p-0 sm:p-0">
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

        <template v-else>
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
                class="flex flex-col gap-4"
              >
                <div class="grid gap-3 lg:grid-cols-2">
                  <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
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
                  </div>

                  <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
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
                  </div>

                  <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                    <div class="flex items-center justify-between gap-2">
                      <span class="text-xs text-muted uppercase">{{ t('admin.stats.cardTokens') }}</span>
                      <span class="text-xs text-muted">
                        {{ t('admin.stats.statTotal') }}:
                        <span class="font-medium">{{ fmtNum(stats.tokens.total) }}</span>
                      </span>
                    </div>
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

                  <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
                    <div class="flex items-center justify-between gap-2">
                      <span class="text-xs text-muted uppercase">{{ t('admin.stats.kbGrowth') }}</span>
                      <span class="text-xs text-muted">
                        {{ t('admin.stats.statTotal') }}:
                        <span class="font-medium">{{ fmtNum(stats.documents.added) }}</span>
                      </span>
                    </div>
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
                      class="py-6 text-center text-xs text-muted"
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
          </div>
        </template>
      </UContainer>
    </template>
  </UDashboardPanel>
</template>
