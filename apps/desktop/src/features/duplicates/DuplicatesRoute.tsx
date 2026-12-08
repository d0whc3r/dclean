import { useSearch } from '@tanstack/react-router'

import { Duplicates } from './Duplicates'

/**
 * Duplicates with the folder of a link, such as Find duplicates here in the Explorer. Duplicates
 * already has the most imports that a file may have, so this reads the link for it.
 */
export function DuplicatesRoute() {
  return <Duplicates linked={useSearch({ from: '/duplicates' }).root} />
}
