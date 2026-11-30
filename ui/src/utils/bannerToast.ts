import type { ButtonProps } from '@nuxt/ui'
import type { Banner } from '../types/banners'

export const BANNER_TOAST_ICONS = {
  info: 'i-lucide-info',
  warning: 'i-lucide-triangle-alert',
  error: 'i-lucide-alert-circle'
} as const

function linkAction(banner: Banner): ButtonProps {
  const href = banner.link ?? undefined
  return {
    label: banner.linkTitle ?? href,
    href,
    target: '_blank',
    color: 'neutral',
    variant: 'link'
  }
}

export function bannerToastOptions(banner: Banner, onExpire?: (id: string) => void) {
  const icon = banner.icon ? BANNER_TOAST_ICONS[banner.icon] : undefined
  const color = banner.icon ?? undefined
  const durationSeconds = banner.duration ?? 0
  const durationMs = durationSeconds > 0 ? durationSeconds * 1000 : 0
  const description = banner.body || undefined
  const actions = banner.link ? [linkAction(banner)] : undefined

  function handleOpenUpdate(open: boolean) {
    if (open || banner.sticky) return
    onExpire?.(banner.id)
  }

  function preventSwipe(event: { preventDefault(): void }) {
    if (banner.sticky) event.preventDefault()
  }

  return {
    id: banner.id,
    title: banner.title,
    description,
    icon,
    color,
    duration: durationMs,
    close: !banner.sticky,
    'onUpdate:open': handleOpenUpdate,
    'onSwipeEnd': preventSwipe,
    actions
  }
}
