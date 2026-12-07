import type { Safety } from '@dclean/api'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@dclean/ui/components/select'

const LEVELS = [
  { value: 'safe', label: 'Safe' },
  { value: 'caution', label: 'Caution' },
  { value: 'dangerous', label: 'Dangerous' },
] as const

/** A choice of a safety level. */
export function SafetySelect({
  id,
  value,
  onChange,
}: {
  id: string
  value: Safety
  onChange: (value: Safety) => void
}) {
  return (
    <Select
      items={LEVELS}
      value={value}
      onValueChange={(next) => {
        const level = LEVELS.find((item) => item.value === next)
        if (level !== undefined) {
          onChange(level.value)
        }
      }}
    >
      <SelectTrigger id={id} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {LEVELS.map((level) => (
          <SelectItem key={level.value} value={level.value}>
            {level.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
