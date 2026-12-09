<script setup lang="ts">
import { ref, computed, onMounted, onScopeDispose } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { useStorage } from '@vueuse/core'
import { apiFetch } from '../api'
import { useChats } from '../composables/useChats'
import { useChatDraft } from '../composables/useChatDraft'
import { useCsrf } from '../composables/useCsrf'
import { useUserSession } from '../composables/useUserSession'
import { useModalBanners } from '../composables/useBanners'
import { useSuggestions } from '../composables/useSuggestions'
import { useModels } from '../composables/useModels'
import Navbar from '../components/Navbar.vue'
import BannerModal from '../components/BannerModal.vue'
import { useBranding } from '../composables/useBranding'
import { chatListItemSchema } from '../types/chats'
import type { Suggestion } from '../types/suggestions'
import type { ModelOption } from '../../shared/utils/models'

const { branding } = useBranding()

const { fetchChats } = useChats()
const { csrf, headerName } = useCsrf()
const model = useStorage<string>('model', 'simple')
const { user } = useUserSession()
const toast = useToast()
const { t } = useI18n()
const { input, submit, commit, restore } = useChatDraft('draft.new-chat')
const loading = ref(false)
const router = useRouter()

const { suggestions } = useSuggestions()
const { models } = useModels()

const chips = computed(() =>
  suggestions.value.map((suggestion) => ({
    suggestion,
    model: models.value.find((m: ModelOption) => m.value === suggestion.scenario)
  }))
)

function applySuggestion(suggestion: Suggestion) {
  model.value = suggestion.scenario
  input.value = `${suggestion.title}\n${suggestion.prompt}`
}

const { load, modals, markRead, markModalShown } = useModalBanners()
const bannerModal = useOverlay().create(BannerModal)
const modalChainBusy = ref(false)
let closedByUnmount = false

// overlays are rendered globally by UApp — close explicitly when leaving the page
onScopeDispose(() => {
  closedByUnmount = true
  bannerModal.close()
})

async function showNextBannerModal() {
  const banner = modals.value[0]
  if (!banner || closedByUnmount) return
  markModalShown(banner.id)
  const dontShowAgain = await bannerModal.open({ banner }).result
  if (closedByUnmount) return
  if (dontShowAgain) markRead(banner.id)
  await showNextBannerModal()
}

async function showBannerModals() {
  if (modalChainBusy.value) return
  modalChainBusy.value = true
  try {
    await load()
    if (modals.value.length === 0) return
    await showNextBannerModal()
  } catch (error) {
    console.error('failed to load banner modals', error)
  } finally {
    modalChainBusy.value = false
  }
}

onMounted(() => {
  void showBannerModals()
})

const greeting = computed(() => {
  const hour = new Date().getHours()
  let timeGreeting = t('greeting.evening')
  if (hour < 12) timeGreeting = t('greeting.morning')
  else if (hour < 18) timeGreeting = t('greeting.afternoon')

  const name = user.value?.name?.split(' ')[0] || user.value?.username

  return name ? `${timeGreeting}, ${name}` : `${timeGreeting}`
})

async function createChat(prompt: string) {
  loading.value = true
  try {
    const data: unknown = await apiFetch('/api/chats', {
      method: 'POST',
      headers: { [headerName]: csrf() },
      body: { firstMessage: prompt, model: model.value }
    })
    const parsed = chatListItemSchema.safeParse(data)
    if (!parsed.success) throw new Error('invalid response')

    commit()
    await fetchChats()
    router.push(`/chat/${parsed.data.id}`)
  } catch {
    restore()
    toast.add({
      description: t('errors.failedToCreateChat'),
      icon: 'i-lucide-alert-circle',
      color: 'error'
    })
  } finally {
    loading.value = false
  }
}

function onSubmit() {
  if (loading.value) return
  const text = submit()
  if (text === null) return
  void createChat(text)
}
</script>

<template>
  <UDashboardPanel
    id="home"
    class="min-h-0"
    :ui="{ body: 'p-0 sm:p-0' }"
  >
    <template #header>
      <Navbar />
    </template>

    <template #body>
      <UContainer class="flex-1 flex flex-col justify-center gap-4 sm:gap-6 py-8">
        <div class="flex items-center gap-4">
          <img
            v-if="branding?.assistantUrl"
            :src="branding.assistantUrl"
            :alt="branding.name"
            class="size-15 shrink-0 rounded-2xl object-contain"
          >
          <h1 class="text-3xl sm:text-4xl text-highlighted font-bold">
            {{ greeting }}
          </h1>
        </div>

        <UChatPrompt
          v-model="input"
          :maxrows="30"
          :placeholder="t('placeholders.chatInputPrompt')"
          class="[view-transition-name:chat-prompt]"
          variant="subtle"
          :ui="{ base: 'px-1.5' }"
          @submit="onSubmit"
        >
          <template #footer>
            <div class="ms-auto flex items-center gap-3">
              <ModelSelect v-model="model" />

              <UChatPromptSubmit
                :status="loading ? 'streaming' : 'ready'"
                color="neutral"
                size="sm"
              />
            </div>
          </template>
        </UChatPrompt>

        <div
          v-if="chips.length"
          class="flex flex-wrap gap-2"
        >
          <UTooltip
            v-for="chip in chips"
            :key="chip.suggestion.id"
            :text="chip.suggestion.explanation"
          >
            <UButton
              :icon="chip.model?.icon ?? 'i-lucide-bot'"
              :label="chip.suggestion.title"
              size="sm"
              color="neutral"
              variant="outline"
              class="rounded-full"
              @click="applySuggestion(chip.suggestion)"
            >
              <template
                v-if="chip.model?.iconUrl"
                #leading
              >
                <img
                  :src="chip.model?.iconUrl"
                  :alt="chip.suggestion.title"
                  class="size-4 rounded-sm object-contain"
                  loading="lazy"
                >
              </template>
            </UButton>
          </UTooltip>
        </div>
      </UContainer>
    </template>
  </UDashboardPanel>
</template>
