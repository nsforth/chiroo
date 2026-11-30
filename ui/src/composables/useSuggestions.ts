import { computed, ref } from 'vue'
import { createSharedComposable } from '@vueuse/core'
import { apiFetch } from '../api'
import { suggestionListSchema, type Suggestion } from '../types/suggestions'

export const useSuggestions = createSharedComposable(() => {
  const raw = ref<Suggestion[]>([])

  async function load() {
    try {
      const data: unknown = await apiFetch('/api/suggestions')
      const parsed = suggestionListSchema.safeParse(data)
      raw.value = parsed.success ? parsed.data.suggestions : []
    } catch (error) {
      console.error('failed to load suggestions', error)
      raw.value = []
    }
  }

  void load()

  const suggestions = computed(() => raw.value.filter((s) => s.active))

  return {
    suggestions
  }
})
