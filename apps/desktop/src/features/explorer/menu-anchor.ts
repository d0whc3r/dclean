import type { MenuContent } from '@dclean/ui/components/menu'
import type { ComponentProps } from 'react'

export type MenuAnchor = NonNullable<ComponentProps<typeof MenuContent>['anchor']>

/** Where a pointer event happened, as the anchor of a menu. */
export function pointAnchor(event: { clientX: number; clientY: number }): MenuAnchor {
  const rect = DOMRect.fromRect({ x: event.clientX, y: event.clientY, width: 0, height: 0 })
  return { getBoundingClientRect: () => rect }
}
