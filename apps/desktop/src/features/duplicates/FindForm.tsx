import { api, hasFolderDialog, type PausedDuplicates } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Input } from '@dclean/ui/components/input'
import { Label } from '@dclean/ui/components/label'
import { Search } from 'lucide-react'
import { useState } from 'react'

import { FolderBrowser } from '@/features/shell/FolderBrowser'

import { FindProgress, PausedSearch } from './FindProgress'
import { ReferenceFolders } from './ReferenceFolders'

const MIB = 1024 * 1024

export interface FindRequest {
  root: string
  /** The folders whose copies are references: they never move. */
  references: string[]
  minSize: number
}

function submitLabel(pending: boolean, paused: boolean): string {
  if (pending) {
    return 'Reading the files'
  }
  return paused ? 'New search' : 'Find duplicates'
}

/** What the search controls do while a search runs or waits paused. */
export interface SearchControls {
  /** The paused search; null when none waits. */
  paused: PausedDuplicates | null
  onResume: (request: FindRequest) => void
  onPause: () => void
  onCancel: () => void
  /** A pause or a cancel is on its way. */
  stopping: boolean
}

interface FindFormProps {
  root: string
  /** The folder of a link, such as Find duplicates here in the Explorer. */
  folder?: string
  pending: boolean
  onFind: (request: FindRequest) => void
  controls: SearchControls
}

/** The folder to read, the reference folders, the smallest file size, "Find duplicates", and the state of the search: running with its progress, or paused. */
export function FindForm({ root, folder: linked, pending, onFind, controls }: FindFormProps) {
  const { paused } = controls
  // An empty field reads the root of the scan. A paused search fills the fields, so Resume reads the same folders.
  const [folder, setFolder] = useState(paused?.roots[0] ?? linked ?? '')
  const [minMib, setMinMib] = useState(paused === null ? '1' : String(paused.min_size / MIB))
  const [browsing, setBrowsing] = useState(false)
  const [references, setReferences] = useState<string[]>(paused?.references ?? [])
  const chosen = folder.trim() === '' ? root : folder.trim()
  const minSize = Math.round(Number(minMib) * MIB)
  const valid = chosen !== '' && Number.isFinite(minSize) && minSize >= 0

  async function browse() {
    if (!hasFolderDialog()) {
      setBrowsing((b) => !b)
      return
    }
    const picked = await api.pickFolder(chosen)
    if (picked !== null) {
      setFolder(picked)
    }
  }

  return (
    <form
      className="grid max-w-3xl gap-3"
      onSubmit={(event) => {
        event.preventDefault()
        onFind({ root: chosen, references, minSize })
      }}
    >
      <div className="flex flex-wrap items-end gap-3">
        <div className="grid min-w-64 flex-1 gap-2">
          <Label htmlFor="duplicates-root">Folder</Label>
          <div className="flex gap-2">
            <Input
              id="duplicates-root"
              value={folder}
              placeholder={root}
              onChange={(event) => setFolder(event.target.value)}
              autoComplete="off"
              spellCheck={false}
              className="measured"
            />
            <Button type="button" variant="outline" onClick={() => void browse()}>
              Browse
            </Button>
          </div>
        </div>
        <div className="grid w-32 gap-2">
          <Label htmlFor="duplicates-min">Smallest file, MiB</Label>
          <Input
            id="duplicates-min"
            type="number"
            min={0}
            step="any"
            value={minMib}
            onChange={(event) => setMinMib(event.target.value)}
            className="measured"
          />
        </div>
        <Button type="submit" disabled={!valid || pending}>
          <Search aria-hidden="true" />
          {submitLabel(pending, paused !== null)}
        </Button>
      </div>
      {browsing && (
        <FolderBrowser
          start={chosen}
          onPick={(path) => {
            setFolder(path)
            setBrowsing(false)
          }}
        />
      )}
      <ReferenceFolders folders={references} onChange={setReferences} />
      {pending && (
        <FindProgress
          onPause={controls.onPause}
          onCancel={controls.onCancel}
          stopping={controls.stopping}
        />
      )}
      {!pending && paused !== null && (
        <PausedSearch
          paused={paused}
          onResume={() => controls.onResume({ root: chosen, references, minSize })}
          onCancel={controls.onCancel}
          busy={controls.stopping}
        />
      )}
    </form>
  )
}
