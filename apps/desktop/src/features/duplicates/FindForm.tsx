import { api, hasFolderDialog } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Input } from '@dclean/ui/components/input'
import { Label } from '@dclean/ui/components/label'
import { Search } from 'lucide-react'
import { useState } from 'react'

import { FolderBrowser } from '@/features/shell/FolderBrowser'

import { FindProgress } from './FindProgress'
import { ReferenceFolders } from './ReferenceFolders'

const MIB = 1024 * 1024

export interface FindRequest {
  root: string
  /** The folders whose copies are references: they never move. */
  references: string[]
  minSize: number
}

/** The folder to read, the reference folders, the smallest file size, "Find duplicates", and the progress while it runs. */
export function FindForm({
  root,
  pending,
  onFind,
}: {
  root: string
  pending: boolean
  onFind: (request: FindRequest) => void
}) {
  // An empty field reads the root of the scan.
  const [folder, setFolder] = useState('')
  const [minMib, setMinMib] = useState('1')
  const [browsing, setBrowsing] = useState(false)
  const [references, setReferences] = useState<string[]>([])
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
          {pending ? 'Reading the files' : 'Find duplicates'}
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
      {pending && <FindProgress />}
    </form>
  )
}
