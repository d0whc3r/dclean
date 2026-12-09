import { api, hasFolderDialog } from '@dclean/api'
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

import { FolderBrowser } from './FolderBrowser'
import { SavedRoots } from './SavedRoots'

/** The scan root in the top bar. It opens a form to scan another folder. */
export function ScopeDialog({
  root,
  onScan,
}: {
  root: string
  onScan: (root: string | null) => void
}) {
  const [open, setOpen] = useState(false)
  const [value, setValue] = useState(root)
  const [browsing, setBrowsing] = useState(false)
  // An empty field scans the config root.
  const typed = value.trim() === '' ? null : value.trim()

  function scan(next: string | null) {
    onScan(next)
    setOpen(false)
  }

  async function browse() {
    if (!hasFolderDialog()) {
      setBrowsing((b) => !b)
      return
    }
    const picked = await api.pickFolder(value)
    if (picked !== null) {
      setValue(picked)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        if (next) {
          setValue(root)
          setBrowsing(false)
        }
      }}
    >
      <DialogTrigger
        render={
          <Button
            variant="outline"
            className="min-w-0 shrink"
            title={root}
            aria-label={`Change the folder to scan, now ${root}`}
          />
        }
      >
        <Folder aria-hidden="true" />
        <span className="truncate measured">{root}</span>
      </DialogTrigger>
      <DialogContent>
        <form
          className="grid min-w-0 gap-4"
          onSubmit={(event) => {
            event.preventDefault()
            scan(typed)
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
            <div className="flex gap-2">
              <Input
                id="scan-root"
                name="root"
                value={value}
                onChange={(event) => setValue(event.target.value)}
                autoComplete="off"
                spellCheck={false}
                className="measured"
              />
              <Button type="button" variant="outline" onClick={() => void browse()}>
                Browse
              </Button>
            </div>
          </div>
          {browsing && (
            <FolderBrowser
              start={typed}
              onPick={(path) => {
                setValue(path)
                setBrowsing(false)
              }}
            />
          )}
          <SavedRoots typed={typed} onScan={scan} />
          <DialogFooter>
            <DialogClose render={<Button variant="outline">Cancel</Button>} />
            <Button type="submit">Scan</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
