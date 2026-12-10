import { Skeleton } from '@dclean/ui/components/skeleton'
import { HardDrive } from 'lucide-react'

import { EmptyState } from '@/components/data'

export function CachesPending() {
  return (
    <div className="grid gap-2" role="status" aria-label="Measuring the tool caches">
      <Skeleton className="h-9 w-full" />
      <Skeleton className="h-9 w-full" />
      <Skeleton className="h-9 w-full" />
    </div>
  )
}

export function NoCaches() {
  return (
    <EmptyState icon={HardDrive} title="No tool caches found">
      None of the cache folders that the rules name exist on this machine.
    </EmptyState>
  )
}
