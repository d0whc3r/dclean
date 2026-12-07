import type { InstalledApp, PlanItem } from '@dclean/api'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@dclean/ui/components/alert-dialog'
import { Button } from '@dclean/ui/components/button'
import { Trash2 } from 'lucide-react'
import { useState } from 'react'

import { formatBytes, formatCount, sumSizes } from '@/lib/format'
import { useStartJobs } from '@/lib/job-queries'

/** The selected items of a plan, Uninstall, and its confirmation. Each item becomes a job. */
export function PlanActions({ app, picked }: { app: InstalledApp; picked: PlanItem[] }) {
  const [confirming, setConfirming] = useState(false)
  const start = useStartJobs()
  return (
    <div className="flex items-center justify-between gap-4">
      <p role="status">
        <span className="measured">{formatCount(picked.length)}</span> selected,{' '}
        <span className="measured">{formatBytes(sumSizes(picked))}</span>
      </p>
      <Button
        disabled={app.scope === 'system' || picked.length === 0 || start.isPending}
        onClick={() => setConfirming(true)}
      >
        <Trash2 aria-hidden="true" />
        Uninstall
      </Button>
      <AlertDialog open={confirming} onOpenChange={setConfirming}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Uninstall {app.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              dclean moves <span className="measured">{formatCount(picked.length)}</span>{' '}
              {picked.length === 1 ? 'item' : 'items'},{' '}
              <span className="measured">{formatBytes(sumSizes(picked))}</span>, to the Trash. Quit
              the app first. The space comes back when you empty the Trash.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                start.mutate(picked.map(({ path }) => ({ path, action: 'uninstall' })))
                setConfirming(false)
              }}
            >
              Move to Trash
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
