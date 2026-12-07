import { Link } from '@tanstack/react-router'
import type * as React from 'react'

import { EMPTY_TRASH_ID, type PartTarget } from './parts'

type Props = Omit<React.ComponentProps<'a'>, 'href' | 'target'> & { target: PartTarget }

/** A part of a stacked bar or a legend row, linked to its view. The Trash part moves the focus to the Empty Trash button. */
export function PartLink({ target, children, ...props }: Props) {
  switch (target) {
    case 'artifacts': {
      return (
        <Link to="/cleanup" {...props}>
          {children}
        </Link>
      )
    }
    case 'caches': {
      return (
        <Link to="/caches" {...props}>
          {children}
        </Link>
      )
    }
    case 'trash': {
      return (
        <a
          {...props}
          href={`#${EMPTY_TRASH_ID}`}
          onClick={(event) => {
            event.preventDefault()
            document.getElementById(EMPTY_TRASH_ID)?.focus()
          }}
        >
          {children}
        </a>
      )
    }
    case 'safe':
    case 'caution':
    case 'dangerous': {
      return (
        <Link to="/cleanup" search={{ safety: target }} {...props}>
          {children}
        </Link>
      )
    }
  }
}
