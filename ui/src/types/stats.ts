import { z } from 'zod'

export const statsScenarioCountSchema = z.object({
  scenario: z.string(),
  count: z.number(),
})
export type StatsScenarioCount = z.infer<typeof statsScenarioCountSchema>

export const statsChatsSchema = z.object({
  total: z.number(),
  byScenario: z.array(statsScenarioCountSchema),
})

export const statsScenarioByNameSchema = z.object({
  name: z.string(),
  count: z.number(),
  completed: z.number(),
  failed: z.number(),
})

export const statsScenariosSchema = z.object({
  total: z.number(),
  completed: z.number(),
  failed: z.number(),
  byName: z.array(statsScenarioByNameSchema),
})

export const statsUsersSchema = z.object({
  total: z.number(),
  new: z.number(),
  active: z.number(),
  inactive: z.number(),
})

export const statsTokensSchema = z.object({
  prompt: z.number(),
  completion: z.number(),
  cachedPrompt: z.number(),
  total: z.number(),
})

export const statsUserEntrySchema = z.object({
  userId: z.string(),
  username: z.string(),
  name: z.string().nullish(),
  chats: z.number(),
  scenarios: z.number(),
  promptTokens: z.number(),
  completionTokens: z.number(),
  cachedPromptTokens: z.number(),
  totalTokens: z.number(),
})
export type StatsUserEntry = z.infer<typeof statsUserEntrySchema>

export const statsVotesSchema = z.object({
  up: z.number(),
  down: z.number(),
})

export const statsKbDocumentsSchema = z.object({
  kbId: z.string(),
  kbName: z.string(),
  added: z.number(),
})

export const statsDocumentsSchema = z.object({
  added: z.number(),
  byKb: z.array(statsKbDocumentsSchema),
})

export const statsTimelinePointSchema = z.object({
  date: z.string(),
  chats: z.number(),
  scenarios: z.number(),
  tokens: z.number(),
})
export type StatsTimelinePoint = z.infer<typeof statsTimelinePointSchema>

export const statsTimelineSchema = z.object({
  granularity: z.enum(['day', 'week', 'month']),
  points: z.array(statsTimelinePointSchema),
})

export const statsResponseSchema = z.object({
  from: z.string(),
  to: z.string(),
  chats: statsChatsSchema,
  scenarios: statsScenariosSchema,
  users: statsUsersSchema,
  tokens: statsTokensSchema,
  perUser: z.array(statsUserEntrySchema),
  votes: statsVotesSchema,
  documents: statsDocumentsSchema,
  timeline: statsTimelineSchema,
})
export type StatsResponse = z.infer<typeof statsResponseSchema>