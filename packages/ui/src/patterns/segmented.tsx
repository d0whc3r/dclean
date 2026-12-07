import { ToggleGroup, ToggleGroupItem } from '@dclean/ui/components/toggle-group'

interface SegmentedProps<T extends string> {
  label: string
  value: T
  options: readonly { value: T; label: string }[]
  onValueChange: (value: T) => void
  className?: string
}

/** A segmented control: a toggle group that always has one option pressed. */
function Segmented<T extends string>({
  label,
  value,
  options,
  onValueChange,
  className,
}: SegmentedProps<T>) {
  return (
    <ToggleGroup
      aria-label={label}
      variant="outline"
      spacing={0}
      value={[value]}
      onValueChange={(next) => {
        const picked = options.find((option) => option.value === next[0])
        if (picked !== undefined) {
          onValueChange(picked.value)
        }
      }}
      className={className}
    >
      {options.map((option) => (
        <ToggleGroupItem
          key={option.value}
          value={option.value}
          className="text-muted-foreground aria-pressed:bg-info/15 aria-pressed:text-foreground"
        >
          {option.label}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

export { Segmented }
