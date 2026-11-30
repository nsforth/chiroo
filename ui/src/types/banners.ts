import { z } from 'zod'

export const bannerSchema = z.object({
  id: z.string(),
  kind: z.enum(['toast', 'modal']),
  title: z.string(),
  body: z.string(),
  link: z.string().url().nullish(),
  linkTitle: z.string().nullish(),
  icon: z.enum(['info', 'warning', 'error']).nullish(),
  sticky: z.boolean(),
  duration: z.number().nullish(),
  startsAt: z.string().nullish(),
  endsAt: z.string().nullish(),
  active: z.boolean(),
  createdAt: z.string(),
  updatedAt: z.string(),
})
export type Banner = z.infer<typeof bannerSchema>

export const bannerListSchema = z.object({
  banners: z.array(bannerSchema),
})
export type BannerList = z.infer<typeof bannerListSchema>

export const bannerRequestSchema = z.object({
  kind: z.enum(['toast', 'modal']),
  title: z.string(),
  body: z.string(),
  link: z.string().url().nullish(),
  linkTitle: z.string().nullish(),
  icon: z.enum(['info', 'warning', 'error']).nullish(),
  sticky: z.boolean(),
  duration: z.number().nullish(),
  startsAt: z.string().nullish(),
  endsAt: z.string().nullish(),
})
export type BannerRequest = z.infer<typeof bannerRequestSchema>
