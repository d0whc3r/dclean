import { ToggleGroup, ToggleGroupItem } from '@dclean/ui/components/toggle-group'
import { Monitor, Moon, Sun } from 'lucide-react'
import { useState } from 'react'

/** The localStorage key that public/theme.js reads before the first paint. */
const THEME_KEY = 'dclean.theme'

const CHOICES = [
  { value: 'system', label: 'System theme', Icon: Monitor },
  { value: 'light', label: 'Light theme', Icon: Sun },
  { value: 'dark', label: 'Dark theme', Icon: Moon },
] as const

type Choice = (typeof CHOICES)[number]['value']

function asChoice(value: string | null | undefined): Choice | undefined {
  return CHOICES.find((choice) => choice.value === value)?.value
}

/** The saved choice, or the system theme when the storage has none, has another value, or is blocked. */
function savedChoice(): Choice {
  try {
    return asChoice(localStorage.getItem(THEME_KEY)) ?? 'system'
  } catch {
    return 'system'
  }
}

/** Picks the system, light, or dark theme. public/theme.js applies it on this storage event. */
export function ThemeSwitch() {
  const [choice, setChoice] = useState(savedChoice)

  function pick(next: Choice) {
    try {
      localStorage.setItem(THEME_KEY, next)
    } catch {
      // ponytail: a full or blocked storage keeps the theme for this page only; it is lost on a reload.
    }
    window.dispatchEvent(new StorageEvent('storage', { key: THEME_KEY, newValue: next }))
    setChoice(next)
  }

  return (
    <ToggleGroup
      aria-label="Theme"
      variant="outline"
      size="sm"
      spacing={0}
      value={[choice]}
      onValueChange={(values) => {
        // Pressing the current choice again leaves no value; the theme stays.
        const next = asChoice(values[0])
        if (next !== undefined) {
          pick(next)
        }
      }}
    >
      {CHOICES.map(({ value, label, Icon }) => (
        <ToggleGroupItem key={value} value={value} aria-label={label} title={label}>
          <Icon aria-hidden="true" />
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}
