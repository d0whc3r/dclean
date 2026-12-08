import { api } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@dclean/ui/components/dialog'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { skipToken, useQuery } from '@tanstack/react-query'

import { Failure } from '@/components/Failure'

import { RuleDetailsBody } from './RuleDetailsBody'

/** The details of the rule `id`, built from its fields, and what the last scan found for it. */
export function RuleDetails({ id, onClose }: { id: string | null; onClose: () => void }) {
  const details = useQuery({
    queryKey: ['rules', id, 'details'],
    queryFn: id === null ? skipToken : () => api.ruleDetails(id),
  })
  const rule = details.data?.rule
  return (
    <Dialog
      open={id !== null}
      onOpenChange={(open) => {
        if (!open) {
          onClose()
        }
      }}
    >
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            {rule?.name ?? 'Rule details'}
            {rule !== undefined && <SafetyBadge safety={rule.safety} />}
          </DialogTitle>
          <DialogDescription>
            {rule === undefined ? `The rule ${id ?? ''}.` : rule.summary}
            {rule?.description != null && ` ${rule.description}`}
          </DialogDescription>
        </DialogHeader>
        {details.isPending && id !== null && (
          <p className="text-muted-foreground">Reading the rule.</p>
        )}
        {details.error !== null && (
          <Failure error={details.error} title="The details of the rule failed" focus={false}>
            <Button onClick={() => void details.refetch()}>Try again</Button>
          </Failure>
        )}
        {details.data !== undefined && <RuleDetailsBody details={details.data} />}
      </DialogContent>
    </Dialog>
  )
}
