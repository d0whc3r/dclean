import { Button } from '@dclean/ui/components/button'

/** The note above a list that a link filtered, with the way back to the whole list. */
export function LinkedFilter({
  children,
  onClear,
}: {
  children: React.ReactNode
  onClear: () => void
}) {
  return (
    <p
      role="status"
      className="flex flex-wrap items-center gap-3 rounded-lg border border-info/40 bg-info/10 px-3 py-2"
    >
      <span className="me-auto">{children}</span>
      <Button variant="outline" size="sm" onClick={onClear}>
        Show all
      </Button>
    </p>
  )
}
