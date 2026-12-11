import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { gitStateQuery, unknownWork } from '@/lib/git-state'

import { GitTrashDialog } from './GitState'

/**
 * Move to Trash with a check of the Git state first: `trash` runs `onTrash` at once when the
 * folder holds no work, and else opens `dialog`, which names the work and asks.
 */
export function useGitTrashCheck(path: string, onTrash: () => void) {
  const queryClient = useQueryClient()
  const [work, setWork] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)

  async function trash() {
    setChecking(true)
    try {
      const state = await queryClient.query(gitStateQuery(path))
      const found = state?.work ?? null
      if (found === null) {
        onTrash()
      } else {
        setWork(found)
      }
    } catch (error) {
      setWork(unknownWork(error))
    } finally {
      setChecking(false)
    }
  }

  const dialog = (
    <GitTrashDialog path={path} work={work} onClose={() => setWork(null)} onTrash={onTrash} />
  )
  return { trash: () => void trash(), checking, dialog }
}
