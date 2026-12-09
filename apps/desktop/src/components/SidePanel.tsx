import { Card } from '@dclean/ui/components/card'
import { Dialog, DialogContent, DialogTitle } from '@dclean/ui/components/dialog'
import type { ReactNode } from 'react'

import { useWidthStep } from '@/lib/width-step'

/**
 * The details of the current row: a card beside its table at the wide step. At the medium and
 * narrow steps, where the card would stack under a long table, it is a drawer from the end edge
 * instead: it shows while `open`, and Esc, its close button, or a click outside calls `onClose`.
 */
export function SidePanel({
  title,
  open,
  onClose,
  className,
  children,
}: {
  /** The name of the card or the drawer. */
  title: string
  open: boolean
  onClose: () => void
  /** The classes of the card. */
  className?: string
  children: ReactNode
}) {
  if (useWidthStep() === 'wide') {
    return (
      <Card role="region" aria-label={title} className={className}>
        {children}
      </Card>
    )
  }
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          onClose()
        }
      }}
    >
      {/* One track as wide as the drawer: a table inside hides columns instead of widening it. */}
      <DialogContent className="top-0 right-0 left-auto h-dvh max-h-dvh w-[min(32rem,100%)] max-w-full translate-x-0 translate-y-0 grid-cols-[minmax(0,1fr)] content-start overflow-x-hidden overflow-y-auto rounded-none rounded-s-xl pt-10 sm:max-w-[min(32rem,100%)]">
        <DialogTitle className="sr-only">{title}</DialogTitle>
        {children}
      </DialogContent>
    </Dialog>
  )
}
