<script setup lang="ts">
import { computed, reactive, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { format, parseISO } from 'date-fns'
import * as z from 'zod'
import type { FormSubmitEvent } from '@nuxt/ui'
import type { Banner, BannerRequest } from '../../types/banners'

const props = defineProps<{
  banner?: Banner
}>()

const emit = defineEmits<{ close: [BannerRequest | undefined] }>()
const { t } = useI18n()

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
  kind: z.enum(['toast', 'modal']),
  title: z.string().refine((v) => v.trim().length > 0, t('admin.banners.titleRequired')),
  body: z.string(),
  link: z.string(),
  linkTitle: z.string(),
  icon: z.enum(['info', 'warning', 'error']),
  sticky: z.boolean(),
  duration: z.string().refine(
    (v) => v.trim() === '' || (Number.isFinite(Number(v)) && Number(v) > 0),
    t('admin.banners.durationInvalid')
  ),
  startsAt: z.string(),
  endsAt: z.string()
})

type Schema = z.output<typeof schema>

const state = reactive<Partial<Schema>>({
  kind: props.banner?.kind ?? 'toast',
  title: props.banner?.title ?? '',
  body: props.banner?.body ?? '',
  link: props.banner?.link ?? '',
  linkTitle: props.banner?.linkTitle ?? '',
  icon: props.banner?.icon ?? 'info',
  sticky: props.banner?.sticky ?? false,
  duration: props.banner?.duration != null ? String(props.banner.duration) : '',
  startsAt: toLocalInput(props.banner?.startsAt),
  endsAt: toLocalInput(props.banner?.endsAt)
})

const isToast = computed(() => state.kind === 'toast')
const form = useTemplateRef('form')

watch(
  () => state.link,
  (link) => {
    if (link && !state.linkTitle) state.linkTitle = link
  }
)

const kindOptions = computed(() => [
  { label: t('admin.banners.toast'), value: 'toast' },
  { label: t('admin.banners.modal'), value: 'modal' }
])

const iconOptions = computed(() => [
  { label: t('admin.banners.info'), value: 'info' },
  { label: t('admin.banners.warning'), value: 'warning' },
  { label: t('admin.banners.error'), value: 'error' }
])

function onSubmit(event: FormSubmitEvent<Schema>) {
  const data = event.data
  const toastFields = data.kind === 'toast'
  if (!toastFields && !data.body.trim()) {
    form.value?.setErrors([{ name: 'body', message: t('admin.banners.bodyRequired') }])
    return
  }
  let link: string | null = null
  let linkTitle: string | null = null
  if (toastFields) {
    const linkValue = data.link.trim()
    if (linkValue && !data.linkTitle.trim()) {
      form.value?.setErrors([{ name: 'linkTitle', message: t('admin.banners.linkLabelRequired') }])
      return
    }
    if (linkValue) {
      const parsed = (() => {
        try {
          return new URL(linkValue)
        } catch {
          return null
        }
      })()
      if (!parsed || (parsed.protocol !== 'http:' && parsed.protocol !== 'https:')) {
        form.value?.setErrors([{ name: 'link', message: t('admin.banners.linkInvalid') }])
        return
      }
      link = linkValue
      linkTitle = data.linkTitle.trim()
    }
  }
  const duration = data.duration.trim()
  emit('close', {
    kind: data.kind,
    title: data.title.trim(),
    body: data.body,
    link,
    linkTitle,
    icon: toastFields ? data.icon : null,
    sticky: toastFields ? data.sticky : false,
    duration: toastFields && duration !== '' ? Number(duration) : null,
    startsAt: fromLocalInput(data.startsAt),
    endsAt: fromLocalInput(data.endsAt)
  })
}
</script>

<template>
  <UModal
    :title="props.banner ? t('admin.banners.edit') : t('admin.banners.new')"
    :close="false"
    :dismissible="false"
    :ui="{
      content: 'max-w-3xl',
      footer: 'flex-row-reverse justify-start'
    }"
  >
    <template #body>
      <UForm
        id="banner-editor-form"
        ref="form"
        :schema="schema"
        :state="state"
        class="flex flex-col gap-2"
        @submit="onSubmit"
      >
        <UFormField
          name="title"
          :label="t('admin.banners.title')"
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
          name="body"
          :label="t('admin.banners.body')"
          :required="!isToast"
          :description="isToast ? t('admin.banners.bodyHintToast') : t('admin.banners.bodyHintModal')"
        >
          <UTextarea
            v-model="state.body"
            class="w-full"
            :rows="10"
            autoresize
            :maxrows="18"
          />
        </UFormField>

        <UFormField
          name="kind"
          :label="t('admin.banners.kind')"
        >
          <USelect
            v-model="state.kind"
            :items="kindOptions"
          />
        </UFormField>

        <div
          class="grid grid-cols-1 gap-2 sm:grid-cols-2"
        >
          <UFormField
            name="startsAt"
            :label="t('admin.banners.startsAt')"
          >
            <UInput
              v-model="state.startsAt"
              type="datetime-local"
            />
          </UFormField>
          <UFormField
            name="endsAt"
            :label="t('admin.banners.endsAt')"
          >
            <UInput
              v-model="state.endsAt"
              type="datetime-local"
            />
          </UFormField>
        </div>

        <div
          v-if="isToast"
          class="grid grid-cols-1 gap-2 sm:grid-cols-2"
        >
          <UFormField
            name="link"
            :label="t('admin.banners.link')"
          >
            <UInput
              v-model="state.link"
              class="w-full"
              type="url"
            />
          </UFormField>
          <UFormField
            name="linkTitle"
            :label="t('admin.banners.linkLabel')"
          >
            <UInput
              v-model="state.linkTitle"
              class="w-full"
            />
          </UFormField>
        </div>

        <UFormField
          v-if="isToast"
          name="icon"
          :label="t('admin.banners.icon')"
        >
          <USelect
            v-model="state.icon"
            :items="iconOptions"
          />
        </UFormField>

        <UFormField
          v-if="isToast"
          name="sticky"
          :label="t('admin.banners.sticky')"
        >
          <USwitch v-model="state.sticky" />
        </UFormField>

        <UFormField
          v-if="isToast"
          name="duration"
          :label="t('admin.banners.duration')"
          :description="t('admin.banners.durationHint')"
        >
          <UInput
            v-model="state.duration"
            inputmode="numeric"
          />
        </UFormField>
      </UForm>
    </template>

    <template #footer>
      <UButton
        type="submit"
        form="banner-editor-form"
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
