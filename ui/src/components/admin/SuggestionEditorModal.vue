<script setup lang="ts">
import { reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import { format, parseISO } from 'date-fns'
import * as z from 'zod'
import type { FormSubmitEvent } from '@nuxt/ui'
import { useModels } from '../../composables/useModels'
import type { Suggestion, SuggestionRequest } from '../../types/suggestions'

const props = defineProps<{
  suggestion?: Suggestion
}>()

const emit = defineEmits<{ close: [SuggestionRequest | undefined] }>()
const { t } = useI18n()
const { models } = useModels()

function toLocalInput(rfc3339: string | null | undefined): string {
  if (!rfc3339) return ''
  try {
    return format(parseISO(rfc3339), "yyyy-MM-dd'T'HH:mm")
  } catch {
    return ''
  }
}

function fromLocalInput(value: string): string | null {
  if (!value) return null
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? null : date.toISOString()
}

const schema = z.object({
  title: z.string().refine((v) => v.trim().length > 0, t('admin.suggestions.titleRequired')),
  scenario: z.string(),
  prompt: z.string().refine((v) => v.trim().length > 0, t('admin.suggestions.promptRequired')),
  explanation: z.string(),
  enabled: z.boolean(),
  startsAt: z.string(),
  endsAt: z.string()
})

type Schema = z.output<typeof schema>

const state = reactive<Schema>({
  title: props.suggestion?.title ?? '',
  scenario: props.suggestion?.scenario ?? models.value[0]?.value ?? 'simple',
  prompt: props.suggestion?.prompt ?? '',
  explanation: props.suggestion?.explanation ?? '',
  enabled: props.suggestion?.enabled ?? true,
  startsAt: toLocalInput(props.suggestion?.startsAt),
  endsAt: toLocalInput(props.suggestion?.endsAt)
})

function onSubmit(event: FormSubmitEvent<Schema>) {
  const data = event.data
  emit('close', {
    title: data.title.trim(),
    scenario: data.scenario,
    prompt: data.prompt,
    explanation: data.explanation.trim(),
    enabled: data.enabled,
    startsAt: fromLocalInput(data.startsAt),
    endsAt: fromLocalInput(data.endsAt)
  })
}
</script>

<template>
  <UModal
    :title="props.suggestion ? t('admin.suggestions.edit') : t('admin.suggestions.new')"
    :close="false"
    :dismissible="false"
    :ui="{
      content: 'max-w-3xl',
      footer: 'flex-row-reverse justify-start'
    }"
  >
    <template #body>
      <UForm
        id="suggestion-editor-form"
        :schema="schema"
        :state="state"
        class="flex flex-col gap-2"
        @submit="onSubmit"
      >
        <UFormField
          name="title"
          :label="t('admin.suggestions.title')"
          required
        >
          <UInput
            v-model="state.title"
            class="w-full"
            autofocus
            size="lg"
          />
        </UFormField>

        <UFormField
          name="scenario"
          :label="t('admin.suggestions.scenario')"
          required
        >
          <ModelSelect v-model="state.scenario" />
        </UFormField>

        <UFormField
          name="prompt"
          :label="t('admin.suggestions.prompt')"
          required
          :description="t('admin.suggestions.promptHint')"
        >
          <UTextarea
            v-model="state.prompt"
            class="w-full"
            :rows="10"
            autoresize
            :maxrows="18"
          />
        </UFormField>

        <UFormField
          name="explanation"
          :label="t('admin.suggestions.explanation')"
          :description="t('admin.suggestions.explanationHint')"
        >
          <UTextarea
            v-model="state.explanation"
            class="w-full"
            :rows="2"
            autoresize
            :maxrows="4"
          />
        </UFormField>

        <UFormField
          name="enabled"
          :label="t('admin.suggestions.enabled')"
        >
          <USwitch v-model="state.enabled" />
        </UFormField>

        <div
          class="grid grid-cols-1 gap-2 sm:grid-cols-2"
        >
          <UFormField
            name="startsAt"
            :label="t('admin.suggestions.startsAt')"
          >
            <UInput
              v-model="state.startsAt"
              type="datetime-local"
            />
          </UFormField>
          <UFormField
            name="endsAt"
            :label="t('admin.suggestions.endsAt')"
          >
            <UInput
              v-model="state.endsAt"
              type="datetime-local"
            />
          </UFormField>
        </div>
      </UForm>
    </template>

    <template #footer>
      <UButton
        type="submit"
        form="suggestion-editor-form"
        :label="t('buttons.save')"
      />
      <UButton
        color="neutral"
        variant="ghost"
        :label="t('buttons.cancel')"
        @click="emit('close', undefined)"
      />
    </template>
  </UModal>
</template>
