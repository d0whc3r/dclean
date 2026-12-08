import { api, type McpConfig } from '@dclean/api'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@dclean/ui/components/alert-dialog'
import { Switch } from '@dclean/ui/components/switch'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

function Setting({
  label,
  note,
  checked,
  onChange,
}: {
  label: string
  note: string
  checked: boolean
  onChange: (checked: boolean) => void
}) {
  return (
    <div className="flex items-start justify-between gap-4">
      <div className="grid gap-0.5">
        <span>{label}</span>
        <span className="text-sm text-muted-foreground">{note}</span>
      </div>
      <Switch checked={checked} onCheckedChange={onChange} aria-label={label} />
    </div>
  )
}

/** The three switches of `[mcp]` in config.toml. Turning on the Trash moves asks first. */
export function McpSettings({ config }: { config: McpConfig }) {
  const queryClient = useQueryClient()
  const save = useMutation({
    mutationFn: (mcp: McpConfig) => api.setMcpConfig(mcp),
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['mcp_status'] }),
  })
  const [asking, setAsking] = useState(false)
  const set = (patch: Partial<McpConfig>) => save.mutate({ ...config, ...patch })
  return (
    <div className="grid gap-4">
      <Setting
        label="MCP server"
        note="dclean mcp starts only when this is on."
        checked={config.enabled === true}
        onChange={(enabled) => set({ enabled })}
      />
      <Setting
        label="Moves to the Trash"
        note="An AI client can move candidates and app leftovers to the Trash. It never deletes for good."
        checked={config.allow_trash === true}
        onChange={(on) => (on ? setAsking(true) : set({ allow_trash: false }))}
      />
      <Setting
        label="GUI link"
        note="An AI client can open sections, set filters, and select candidates in this window."
        checked={config.gui_link === true}
        onChange={(gui_link) => set({ gui_link })}
      />
      <p className="text-sm text-muted-foreground">
        The MCP server reads these settings when it starts. The GUI link starts with the app.
      </p>
      {save.error !== null && <p className="text-sm text-destructive">{save.error.message}</p>}
      <AlertDialog open={asking} onOpenChange={setAsking}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Let AI clients move files to the Trash?</AlertDialogTitle>
            <AlertDialogDescription>
              An AI client can then move the candidates of a scan and the items of an uninstall plan
              to the Trash without asking you. It cannot delete for good, and you can put an item
              back from the Trash.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                setAsking(false)
                set({ allow_trash: true })
              }}
            >
              Allow moves to the Trash
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
