import { Button } from '@dclean/ui/components/button'
import { Input } from '@dclean/ui/components/input'
import { Label } from '@dclean/ui/components/label'
import { Plus, X } from 'lucide-react'
import { useState } from 'react'

import { PathText } from '@/components/data'

/** The reference folders of a search: dclean reads them, and never moves a copy under one. */
export function ReferenceFolders({
  folders,
  onChange,
}: {
  folders: readonly string[]
  onChange: (folders: string[]) => void
}) {
  const [draft, setDraft] = useState('')
  const path = draft.trim()
  const add = () => {
    if (path !== '' && !folders.includes(path)) {
      onChange([...folders, path])
    }
    setDraft('')
  }
  return (
    <div className="grid gap-2">
      <Label htmlFor="duplicates-reference">Reference folders</Label>
      <div className="flex gap-2">
        <Input
          id="duplicates-reference"
          value={draft}
          placeholder="A folder whose copies stay, such as the original tree"
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault()
              add()
            }
          }}
          autoComplete="off"
          spellCheck={false}
          className="measured"
        />
        <Button type="button" variant="outline" disabled={path === ''} onClick={add}>
          <Plus aria-hidden="true" />
          Add reference
        </Button>
      </div>
      {folders.length > 0 && (
        <ul aria-label="Reference folders" className="grid gap-1">
          {folders.map((folder) => (
            <li key={folder} className="flex items-center gap-2 text-sm">
              <PathText path={folder} className="min-w-0 flex-1" />
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label={`Remove ${folder}`}
                onClick={() => onChange(folders.filter((f) => f !== folder))}
              >
                <X aria-hidden="true" />
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
