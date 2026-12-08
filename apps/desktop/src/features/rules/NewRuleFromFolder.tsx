import { Button } from '@dclean/ui/components/button'
import { FilePlus } from 'lucide-react'

import { useRuleFromFolder } from './rule-from-folder'

/** "New rule from this folder" for the folder at `path`. */
export function NewRuleFromFolder({
  path,
  variant = 'outline',
  className,
}: {
  path: string
  variant?: 'outline' | 'ghost'
  className?: string
}) {
  const rule = useRuleFromFolder()
  return (
    <>
      <Button
        variant={variant}
        className={className}
        disabled={rule.pending}
        onClick={() => rule.start(path)}
      >
        <FilePlus aria-hidden="true" />
        New rule from this folder
      </Button>
      {rule.editor}
    </>
  )
}
