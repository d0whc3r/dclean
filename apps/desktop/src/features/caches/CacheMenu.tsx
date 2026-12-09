import { api, type Candidate } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Menu, MenuContent, MenuItem, MenuTrigger } from '@dclean/ui/components/menu'
import { useMutation } from '@tanstack/react-query'
import { Copy, Ellipsis, FolderOpen, FolderTree, ListX, SquareTerminal } from 'lucide-react'
import { toast } from 'sonner'

import { copyText } from '@/lib/clipboard'

import { engineOf } from './engine'

/**
 * The basic actions of a row: open a folder in the Explorer, show it in the file manager, copy its
 * path, copy the command
 * of the tool that removes one item, and `onRemoveOne` when the row has a main action and the
 * rule lists its items.
 */
export function CacheMenu({
  cache,
  onExplore,
  onRemoveOne,
}: {
  cache: Candidate
  onExplore: (path: string) => void
  onRemoveOne: (() => void) | null
}) {
  const reveal = useMutation({
    mutationFn: () => api.revealPath(cache.path),
    onError: (error) => toast(`The folder was not shown: ${error.message}`),
  })
  const folder = engineOf(cache) === null
  const manual = cache.manual_cmd
  if (!folder && manual == null && onRemoveOne == null) {
    return null
  }
  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`More actions for ${cache.rule_name}`}
          />
        }
      >
        <Ellipsis aria-hidden="true" />
      </MenuTrigger>
      <MenuContent align="end" aria-label={`Actions for ${cache.rule_name}`}>
        {folder && (
          <>
            <MenuItem onClick={() => onExplore(cache.path)}>
              <FolderTree aria-hidden="true" />
              Open in Explorer
            </MenuItem>
            <MenuItem onClick={() => reveal.mutate()}>
              <FolderOpen aria-hidden="true" />
              Show in folder
            </MenuItem>
            <MenuItem onClick={() => void copyText(cache.path, 'path')}>
              <Copy aria-hidden="true" />
              Copy path
            </MenuItem>
          </>
        )}
        {manual != null && (
          <MenuItem title={manual} onClick={() => void copyText(manual, 'command')}>
            <SquareTerminal aria-hidden="true" />
            Copy command
          </MenuItem>
        )}
        {onRemoveOne != null && (
          <MenuItem onClick={onRemoveOne}>
            <ListX aria-hidden="true" />
            Remove one…
          </MenuItem>
        )}
      </MenuContent>
    </Menu>
  )
}
