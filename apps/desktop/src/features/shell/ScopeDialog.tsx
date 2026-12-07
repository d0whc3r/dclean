import { Button } from '@dclean/ui/components/button'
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
import { Input } from '@dclean/ui/components/input'
import { Label } from '@dclean/ui/components/label'
import { Folder } from 'lucide-react'
import { useState } from 'react'

/** The scan root in the top bar. It opens a form to scan another folder. */
export function ScopeDialog({
  root,
  onScan,
}: {
  root: string
  onScan: (root: string | null) => void
}) {
  const [open, setOpen] = useState(false)

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="outline"
            className="min-w-0"
            aria-label={`Change the folder to scan, now ${root}`}
          />
        }
      >
        <Folder aria-hidden="true" />
        <span className="truncate measured">{root}</span>
      </DialogTrigger>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={(event) => {
            event.preventDefault()
            const value = new FormData(event.currentTarget).get('root')
            onScan(typeof value === 'string' && value.trim() !== '' ? value.trim() : null)
            setOpen(false)
          }}
        >
          <DialogHeader>
            <DialogTitle>Scan another folder</DialogTitle>
            <DialogDescription>
              dclean scans the folder and everything below it. It does not follow symlinks or cross
              to another disk. Leave the field empty to scan the folder of your config.
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="scan-root">Folder to scan</Label>
            <Input
              id="scan-root"
              name="root"
              defaultValue={root}
              autoComplete="off"
              spellCheck={false}
              className="measured"
            />
          </div>
          <DialogFooter>
            <DialogClose render={<Button variant="outline">Cancel</Button>} />
            <Button type="submit">Scan</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
