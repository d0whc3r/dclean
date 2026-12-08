import { api, type RuleView } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { useMutation } from '@tanstack/react-query'
import { toast } from 'sonner'

/**
 * Export selected: one TOML file of the selected rules, through the save dialog of the desktop
 * app or a download in the browser. The file loads again through `[rules] files` of config.toml.
 */
export function ExportRules({ rules }: { rules: RuleView[] }) {
  const save = useMutation({
    mutationFn: (ids: string[]) => api.saveRules(ids),
    onSuccess: (saved) => {
      if (!saved) {
        return
      }
      toast(`Exported ${rules.length} ${rules.length === 1 ? 'rule' : 'rules'}.`)
      const commands = rules.filter((rule) => rule.clean_cmd !== null).map((rule) => rule.id)
      if (commands.length > 0) {
        toast.warning(
          `${commands.join(', ')} ${commands.length === 1 ? 'has' : 'have'} a clean command, so it loads only from rules.d, not from [rules] files.`,
        )
      }
    },
    onError: (error) => {
      toast(`The rules were not exported: ${error.message}`)
    },
  })
  return (
    <Button
      variant="outline"
      disabled={rules.length === 0 || save.isPending}
      title={rules.length === 0 ? 'Select one or more rules in the table first.' : undefined}
      onClick={() => save.mutate(rules.map((rule) => rule.id))}
    >
      Export selected
    </Button>
  )
}
