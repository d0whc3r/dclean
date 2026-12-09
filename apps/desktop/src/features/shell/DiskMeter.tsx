import type { AppState } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Popover, PopoverTrigger } from '@dclean/ui/components/popover'
import { useQuery } from '@tanstack/react-query'
import { HardDrive } from 'lucide-react'
import { useState } from 'react'

import { diskQuery, trashQuery } from '@/features/overview/queries'
import { formatBytes } from '@/lib/format'

import { diskTone, snapshotNote, usedPercent, volumeLabel, type DiskTone } from './disk-meter'
import { DiskBreakdown } from './DiskBreakdown'

const BAR_CLASS: Record<DiskTone, string> = {
  normal: 'bg-info',
  warning: 'bg-primary',
  critical: 'bg-destructive',
}

const ICON_CLASS: Record<DiskTone, string> = {
  normal: 'text-muted-foreground',
  warning: 'text-primary',
  critical: 'text-destructive',
}

/** Always-visible disk usage indicator in the persistent top bar, with a breakdown popover. */
export function DiskMeter({ state }: { state: AppState }) {
  const [open, setOpen] = useState(false)
  const { data: disk } = useQuery(diskQuery(state.root))
  const { data: trash } = useQuery(trashQuery)

  if (disk === undefined) {
    return null
  }

  const pct = usedPercent(disk)
  const tone = diskTone(pct)
  const label = volumeLabel(disk.mount)

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        className={buttonVariants({ variant: 'outline', size: 'sm' })}
        title={`${disk.mount}: ${formatBytes(disk.free_bytes)} free (${pct}% used)`}
        aria-label={`Disk ${disk.mount}: ${formatBytes(disk.free_bytes)} free, ${pct}% used`}
        data-tone={tone}
      >
        <HardDrive aria-hidden="true" className={ICON_CLASS[tone]} />
        <span className="max-w-20 truncate measured text-muted-foreground narrow:hidden">
          {label}
        </span>
        <span
          aria-hidden="true"
          className="h-1.5 w-14 overflow-hidden rounded-full bg-border compact:hidden"
        >
          <span
            style={{ width: `${pct}%` }}
            className={`block h-full rounded-full ${BAR_CLASS[tone]}`}
          />
        </span>
        <span className="measured">{formatBytes(disk.free_bytes)} free</span>
        <span className="measured text-muted-foreground">{pct}%</span>
      </PopoverTrigger>
      <DiskBreakdown
        disk={disk}
        pct={pct}
        cleanableBytes={state.summary?.cleanable_bytes}
        trash={trash}
        note={snapshotNote(disk)}
        onNavigate={() => setOpen(false)}
      />
    </Popover>
  )
}
