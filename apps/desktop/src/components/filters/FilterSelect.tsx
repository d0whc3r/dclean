import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@dclean/ui/components/select'
import { cn } from '@dclean/ui/lib/utils'

import { FilterItem } from './FilterBar'

export interface FilterOption<T> {
  value: T
  label: string
}

/**
 * A choice of one option at a fixed width, so a long value never resizes the bar. It is not a
 * filter, so it has no clear button: for example the grouping of a table.
 */
export function Choice<T extends string | number>({
  label,
  value,
  options,
  onChange,
  className,
}: {
  /** The name of the select for screen readers, such as `Group by`. */
  label: string
  value: T
  options: readonly FilterOption<T>[]
  onChange: (value: T) => void
  className?: string
}) {
  return (
    <Select
      items={options}
      value={value}
      onValueChange={(next) => {
        const picked = options.find((option) => option.value === next)
        if (picked !== undefined) {
          onChange(picked.value)
        }
      }}
    >
      <SelectTrigger
        aria-label={label}
        title={label}
        size="sm"
        className={cn(
          'w-40 *:data-[slot=select-value]:min-w-0 *:data-[slot=select-value]:truncate',
          className,
        )}
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/**
 * A select of a `FilterBar`. A value other than `clearValue` is an active filter with a button
 * that sets `clearValue` again.
 */
export function FilterSelect<T extends string | number>({
  clearValue,
  ...props
}: {
  /** The name of the select for screen readers, such as `Ecosystem`. */
  label: string
  value: T
  options: readonly FilterOption<T>[]
  onChange: (value: T) => void
  /** The value that keeps every row, such as the value of "All ecosystems". */
  clearValue: T
}) {
  const active = props.value !== clearValue
  return (
    <FilterItem label={props.label} active={active} onClear={() => props.onChange(clearValue)}>
      {/* The clear button covers the chevron. */}
      <Choice {...props} className={cn(active && '[&>svg:last-child]:invisible')} />
    </FilterItem>
  )
}
