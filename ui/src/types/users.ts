import { z } from 'zod'

export const adminUserSchema = z.object({
  id: z.string(),
  username: z.string(),
  name: z.string().nullish(),
  email: z.string().nullish(),
  ssoId: z.string(),
  avatarUrl: z.string().nullish(),
  admin: z.boolean(),
  createdAt: z.string(),
  lastLoginAt: z.string().nullish(),
})
export type AdminUser = z.infer<typeof adminUserSchema>

export const userPageSchema = z.object({
  items: z.array(adminUserSchema),
  total: z.number(),
})
export type UserPage = z.infer<typeof userPageSchema>

export const userSortFields = ['username', 'email', 'ssoId', 'admin', 'createdAt', 'lastLoginAt'] as const
export type UserSortField = (typeof userSortFields)[number]
export type SortOrder = 'asc' | 'desc'
