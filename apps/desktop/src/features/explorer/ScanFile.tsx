import { api, MAX_EXPORT_BYTES, type ImportedScan } from '@dclean/api'
import { Button, buttonVariants } from '@dclean/ui/components/button'
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@dclean/ui/components/dialog'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { FileDown, FileUp } from 'lucide-react'
import { useRef, useState } from 'react'
import { toast } from 'sonner'

import { countScanRead } from '@/lib/scan-events'

/** An RFC 3339 time in UTC as "2026-12-07 10:00:00 UTC". */
function utc(time: string): string {
  return time.replace('T', ' ').replace(/Z$/u, ' UTC')
}

const AGE = new Intl.RelativeTimeFormat('en', { numeric: 'auto' })
const AGE_UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['day', 86_400],
  ['hour', 3600],
  ['minute', 60],
]

/** The age of an RFC 3339 time at `now`, as "3 hours ago". */
function scanAge(time: string, now = Date.now()): string {
  const seconds = Math.max(0, (now - Date.parse(time)) / 1000)
  if (Number.isNaN(seconds)) {
    return `at ${utc(time)}`
  }
  const unit = AGE_UNITS.find(([, size]) => seconds >= size)
  return unit === undefined
    ? 'less than a minute ago'
    : AGE.format(-Math.floor(seconds / unit[1]), unit[0])
}

/** Export scan: first says what the file holds, then saves it. */
export function ExportScan({ root }: { root: string }) {
  const [open, setOpen] = useState(false)
  const save = useMutation({
    mutationFn: () => api.saveScanExport(),
    onSuccess: (saved) => {
      setOpen(false)
      if (saved) {
        toast('Saved the scan export.')
      }
    },
  })
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonVariants({ variant: 'outline', size: 'sm' })}>
        <FileDown aria-hidden="true" />
        Export scan
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Export the scan</DialogTitle>
          <DialogDescription>
            The file holds the full path <span className="measured wrap-anywhere">{root}</span>, the
            full name, size, and modification time of every folder and file in it, and the paths
            that the scan could not read. Share it only with people who may see these names.
          </DialogDescription>
        </DialogHeader>
        {save.isError && (
          <p role="alert" className="m-0 text-sm text-destructive">
            The export was not saved: {save.error.message}
          </p>
        )}
        <DialogFooter>
          <DialogClose className={buttonVariants({ variant: 'outline' })}>Cancel</DialogClose>
          <Button disabled={save.isPending} onClick={() => save.mutate()}>
            Save export
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function readExport(file: File): Promise<string> {
  if (file.size > MAX_EXPORT_BYTES) {
    throw new Error(
      `${file.name} has ${file.size} bytes, more than the limit of ${MAX_EXPORT_BYTES / 1024 ** 2} MiB`,
    )
  }
  return file.text()
}

/** Open export: shows a scan export read-only in place of the last scan. */
export function OpenScanExport() {
  const input = useRef<HTMLInputElement>(null)
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const open = useMutation({
    mutationFn: async (file: File) => api.openScanExport(await readExport(file)),
    onSuccess: async () => {
      countScanRead(queryClient)
      await queryClient.invalidateQueries()
      await navigate({ to: '/explorer', search: {} })
    },
    onError: (error) => toast(`The scan export did not open: ${error.message}`),
  })
  return (
    <>
      <input
        ref={input}
        type="file"
        accept=".json,application/json"
        aria-label="Scan export file"
        className="hidden"
        onChange={(event) => {
          const file = event.target.files?.[0]
          event.target.value = ''
          if (file !== undefined) {
            open.mutate(file)
          }
        }}
      />
      <Button
        variant="outline"
        size="sm"
        disabled={open.isPending}
        onClick={() => input.current?.click()}
      >
        <FileUp aria-hidden="true" />
        Open export
      </Button>
    </>
  )
}

/**
 * The mark of a tree that dclean does not act on: an open scan export, with what it recorded, or
 * the cached last scan, with its age, while a new scan runs.
 */
export function ImportedNote({ imported }: { imported: ImportedScan }) {
  if (imported.cached) {
    return (
      <p
        role="status"
        className="m-0 rounded-lg border border-info/40 bg-info/10 px-4 py-3 text-sm"
      >
        The last scan of <span className="measured wrap-anywhere">{imported.root}</span>,{' '}
        <time dateTime={imported.scanned_at} title={utc(imported.scanned_at)}>
          {scanAge(imported.scanned_at)}
        </time>
        . A new scan runs and replaces it when it ends. dclean cleans nothing from it.
      </p>
    )
  }
  return (
    <p role="status" className="m-0 rounded-lg border border-info/40 bg-info/10 px-4 py-3 text-sm">
      Read-only scan export of <span className="measured wrap-anywhere">{imported.root}</span>,
      recorded <time dateTime={imported.scanned_at}>{utc(imported.scanned_at)}</time>. dclean does
      not clean, reveal, open, or run a command for its paths, also when they exist on this machine.
      Rescan to leave it.
    </p>
  )
}
