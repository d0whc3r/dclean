import type { McpStatus } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Copy } from 'lucide-react'
import { toast } from 'sonner'

function linkNote({ config, link_live }: McpStatus): string {
  if (link_live) {
    return 'The GUI link is live: an AI client can drive this window.'
  }
  if (config.enabled !== true || config.gui_link === false) {
    return 'The GUI link is off. Turn on the MCP server and the GUI link, then open the app again.'
  }
  return 'No app answers on the GUI link now. Open the app again to start it.'
}

/** The registration command with a copy button, and the state of the GUI link. */
export function SetupHelp({ status }: { status: McpStatus }) {
  async function copy() {
    try {
      await navigator.clipboard.writeText(status.register_command)
      toast('Copied the command.')
    } catch {
      toast('The clipboard is not available.')
    }
  }
  return (
    <div className="grid gap-3">
      <p>Register the server in Claude Code:</p>
      <span className="flex items-center justify-between gap-2 rounded-lg border bg-muted py-1 ps-3 pe-1 font-mono text-info">
        {status.register_command}
        <Button variant="ghost" size="sm" onClick={() => void copy()}>
          <Copy aria-hidden="true" /> Copy
        </Button>
      </span>
      <p className="text-sm text-muted-foreground">
        Another MCP client runs the command dclean mcp over stdio.
      </p>
      <p className={status.link_live ? undefined : 'text-muted-foreground'}>{linkNote(status)}</p>
    </div>
  )
}
