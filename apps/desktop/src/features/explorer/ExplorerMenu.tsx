import { Menu, MenuContent, MenuItem, MenuSeparator } from '@dclean/ui/components/menu'
import { Fragment, type RefObject } from 'react'

import type { EntryAction } from './entry-actions'
import type { MenuAnchor } from './menu-anchor'

/** The actions on one entry of the Explorer, opened by a right click, a key, or a row button. */
export function ExplorerMenu({
  name,
  actions,
  anchor,
  returnFocus,
  onClose,
}: {
  name: string
  actions: EntryAction[]
  /** Null while the menu is closed. */
  anchor: MenuAnchor | null
  returnFocus: RefObject<HTMLElement | null>
  onClose: () => void
}) {
  return (
    <Menu
      open={anchor !== null}
      onOpenChange={(open) => {
        if (!open) {
          onClose()
        }
      }}
    >
      {anchor !== null && (
        <MenuContent anchor={anchor} aria-label={`Actions for ${name}`} finalFocus={returnFocus}>
          {actions.map((action, index) => (
            <Fragment key={action.label}>
              {index > 0 && actions[index - 1]?.group !== action.group && <MenuSeparator />}
              <MenuItem disabled={action.off !== undefined} title={action.off} onClick={action.run}>
                <action.icon aria-hidden="true" />
                {action.label}
              </MenuItem>
            </Fragment>
          ))}
        </MenuContent>
      )}
    </Menu>
  )
}
