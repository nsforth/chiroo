import { z } from 'zod'

export const modelSchema = z.object({
  id: z.string(),
  icon: z.string(),
  iconUrl: z.string().nullish(),
})
export type ApiModel = z.infer<typeof modelSchema>

/** UI-side model option (localized label + resolved icon), built from ApiModel. */
export interface ModelOption {
  label: string
  value: string
  icon: string
  iconUrl?: string
  description?: string
}
