import type { ReactNode } from 'react'

/** The title and the lead text of a section. */
export function ViewHead({
  id,
  title,
  children,
}: {
  id: string
  title: string
  children?: ReactNode
}) {
  return (
    <div className="grid max-w-[80ch] gap-2">
      <h1 id={id} className="text-2xl">
        {title}
      </h1>
      {children !== undefined && <p className="text-muted-foreground">{children}</p>}
    </div>
  )
}
