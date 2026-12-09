import { Button } from '@dclean/ui/components/button'
import { InputGroup, InputGroupAddon, InputGroupInput } from '@dclean/ui/components/input-group'
import { Search, X } from 'lucide-react'
import { useRef, type ReactNode } from 'react'

import { formatCount } from '@/lib/format'

/**
 * One filter of a `FilterBar`. An active filter carries `data-active` and a tint, and shows a
 * button that clears it over its end, so the bar never moves. A child that has no chevron to
 * cover, such as a group of toggles, keeps room for the button with `pe-7`. After a clear, the
 * focus moves to the first control of the filter, because the clear button goes away.
 */
export function FilterItem({
  label,
  active,
  onClear,
  children,
}: {
  label: string
  active: boolean
  onClear: () => void
  children: ReactNode
}) {
  const ref = useRef<HTMLDivElement>(null)
  return (
    <div
      ref={ref}
      data-active={active || undefined}
      className="relative inline-flex shrink-0 items-center rounded-lg data-active:bg-info/10 data-active:ring-1 data-active:ring-info/60"
    >
      {children}
      {active && (
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={`Clear ${label}`}
          title={`Clear ${label}`}
          className="absolute end-1"
          onClick={() => {
            onClear()
            ref.current?.querySelector<HTMLElement>('button, input')?.focus()
          }}
        >
          <X aria-hidden="true" />
        </Button>
      )}
    </div>
  )
}

/**
 * The filters of a table in one order on every page: the search, the filters, "Clear filters",
 * then the actions at the end. "Clear filters" empties the search, calls `onClearAll`, and moves
 * the focus to the search. With `shown`, screen readers hear the number of rows that the filters show.
 */
export function FilterBar({
  label,
  query,
  onQuery,
  active = false,
  onClearAll,
  shown,
  children,
  actions,
}: {
  /** The name and placeholder of the search, such as `Filter by path`. */
  label: string
  query: string
  onQuery: (query: string) => void
  /** Whether a filter in `children` differs from its default. */
  active?: boolean
  /** Puts the filters in `children` back to their defaults. */
  onClearAll?: () => void
  /** The number of rows that the filters show. */
  shown?: number
  children?: ReactNode
  actions?: ReactNode
}) {
  const search = useRef<HTMLInputElement>(null)
  return (
    <div role="group" aria-label="Filters" className="flex flex-wrap items-center gap-2">
      <InputGroup className="w-64 narrow:w-full">
        <InputGroupAddon>
          <Search aria-hidden="true" />
        </InputGroupAddon>
        <InputGroupInput
          ref={search}
          type="search"
          value={query}
          onChange={(event) => onQuery(event.target.value)}
          placeholder={label}
          aria-label={label}
          autoComplete="off"
        />
      </InputGroup>
      {children}
      <Button
        variant="outline"
        size="sm"
        disabled={!active && query === ''}
        onClick={() => {
          onQuery('')
          onClearAll?.()
          search.current?.focus()
        }}
      >
        <X aria-hidden="true" />
        Clear filters
      </Button>
      {shown !== undefined && (
        <p role="status" className="sr-only">
          {formatCount(shown)} shown
        </p>
      )}
      {actions !== undefined && (
        <div className="ms-auto flex flex-wrap items-center gap-2">{actions}</div>
      )}
    </div>
  )
}
