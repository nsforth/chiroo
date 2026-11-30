import { z } from 'zod'

export const suggestionSchema = z.object({
  id: z.string(),
  title: z.string(),
  scenario: z.string(),
  prompt: z.string(),
  explanation: z.string(),
  enabled: z.boolean(),
  startsAt: z.string().nullish(),
  endsAt: z.string().nullish(),
  active: z.boolean(),
  createdAt: z.string(),
  updatedAt: z.string(),
})
export type Suggestion = z.infer<typeof suggestionSchema>

export const suggestionListSchema = z.object({
  suggestions: z.array(suggestionSchema),
})

export const suggestionRequestSchema = z.object({
  title: z.string(),
  scenario: z.string(),
  prompt: z.string(),
  explanation: z.string(),
  enabled: z.boolean(),
  startsAt: z.string().nullish(),
  endsAt: z.string().nullish(),
})
export type SuggestionRequest = z.infer<typeof suggestionRequestSchema>
