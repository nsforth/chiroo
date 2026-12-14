<script setup lang="ts">
import { reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import * as z from 'zod'
import type { FormSubmitEvent } from '@nuxt/ui'
import type { AdminUser } from '../../types/users'

const props = defineProps<{
  user?: AdminUser
}>()

const emit = defineEmits<{
  close: [
    | {
        ssoId: string
        username: string
        name: string | null
        email: string | null
        avatarUrl: string | null
      }
    | undefined
  ]
}>()
const { t } = useI18n()

const isEdit = !!props.user

const schema = z.object({
  ssoId: z.string().refine((v) => v.trim().length > 0, t('admin.users.ssoIdRequired')),
  username: z.string().refine((v) => v.trim().length > 0, t('admin.users.usernameRequired')),
  name: z.string(),
  email: z.string(),
  avatarUrl: z.string(),
})

type Schema = z.output<typeof schema>

const state = reactive<Partial<Schema>>({
  ssoId: props.user?.ssoId ?? '',
  username: props.user?.username ?? '',
  name: props.user?.name ?? '',
  email: props.user?.email ?? '',
  avatarUrl: props.user?.avatarUrl ?? '',
})

function onSubmit(event: FormSubmitEvent<Schema>) {
  const data = event.data
  emit('close', {
    ssoId: data.ssoId.trim(),
    username: data.username.trim(),
    name: data.name.trim() || null,
    email: data.email.trim() || null,
    avatarUrl: data.avatarUrl.trim() || null,
  })
}
</script>

<template>
  <UModal
    :title="isEdit ? t('admin.users.edit') : t('admin.users.new')"
    :close="false"
    :dismissible="false"
    :ui="{
      content: 'max-w-lg',
      footer: 'flex-row-reverse justify-start'
    }"
  >
    <template #body>
      <UForm
        id="user-editor-form"
        :schema="schema"
        :state="state"
        class="flex flex-col gap-2"
        @submit="onSubmit"
      >
        <UFormField
          name="ssoId"
          :label="t('admin.users.fieldSsoId')"
          required
          :description="
            isEdit ? t('admin.users.ssoIdChangeHint') : t('admin.users.ssoIdHint')
          "
        >
          <UInput
            v-model="state.ssoId"
            class="w-full"
            autofocus
            size="lg"
          />
        </UFormField>

        <UFormField
          name="username"
          :label="t('admin.users.fieldUsername')"
          :required="!isEdit"
          :description="
            isEdit
              ? t('admin.users.usernameImmutableHint')
              : t('admin.users.usernameHint')
          "
        >
          <UInput
            v-model="state.username"
            class="w-full"
            :disabled="isEdit"
          />
        </UFormField>

        <UFormField
          name="name"
          :label="t('admin.users.fieldName')"
          :description="t('admin.users.profileSyncHint')"
        >
          <UInput
            v-model="state.name"
            class="w-full"
          />
        </UFormField>

        <UFormField
          name="email"
          :label="t('admin.users.fieldEmail')"
        >
          <UInput
            v-model="state.email"
            type="email"
            class="w-full"
          />
        </UFormField>

        <UFormField
          name="avatarUrl"
          :label="t('admin.users.fieldAvatarUrl')"
        >
          <UInput
            v-model="state.avatarUrl"
            type="url"
            class="w-full"
          />
        </UFormField>
      </UForm>
    </template>

    <template #footer>
      <UButton
        type="submit"
        form="user-editor-form"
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
