import { z } from 'zod'

export const adminUserSchema = z.object({
  id: z.string(),
  username: z.string(),
  name: z.string().nullish(),
  email: z.string().nullish(),
  ssoId: z.string(),
  avatarUrl: z.string().nullish(),
  admin: z.boolean(),
  locked: z.boolean(),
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

// Restricted field sets mirroring the backend CreateUser/UpdateUser domain
// types: no `admin` flag (admin access is managed outside the admin panel)
// and no `username` on update (immutable, the IdP owns it).
export const userCreateRequestSchema = z.object({
  ssoId: z.string(),
  username: z.string(),
  name: z.string().nullish(),
  email: z.string().nullish(),
  avatarUrl: z.string().nullish(),
})
export type UserCreateRequest = z.infer<typeof userCreateRequestSchema>

export const userUpdateRequestSchema = z.object({
  ssoId: z.string(),
  name: z.string().nullish(),
  email: z.string().nullish(),
  avatarUrl: z.string().nullish(),
})
export type UserUpdateRequest = z.infer<typeof userUpdateRequestSchema>
