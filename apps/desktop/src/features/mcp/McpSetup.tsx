import {
  api,
  type McpClient,
  type McpDetectState,
  type McpStats,
  type McpStatus,
  type McpWritePlan,
} from '@dclean/api'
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
import { Button } from '@dclean/ui/components/button'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { CircleCheck, CircleDashed, Copy } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { toast } from 'sonner'

import { formatTime } from './mcp-data'
import { mcpClientsQuery } from './queries'

const DETECTED: Record<McpDetectState, string> = {
  registered: 'Added',
  not_registered: 'Not added',
  no_file: 'No config file',
  unreadable: 'Cannot read',
  not_checked: 'Not checked',
}

async function copy(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast(`Copied the ${what}.`)
  } catch {
    toast('The clipboard is not available.')
  }
}

function CopyBlock({ text, what }: { text: string; what: string }) {
  return (
    <div className="flex items-start justify-between gap-2 rounded-lg border bg-muted py-1 ps-3 pe-1">
      <pre className="min-w-0 flex-1 py-1 font-mono text-sm wrap-anywhere whitespace-pre-wrap text-info">
        {text}
      </pre>
      <Button
        variant="ghost"
        size="sm"
        aria-label={`Copy the ${what}`}
        onClick={() => void copy(text, what)}
      >
        <Copy aria-hidden="true" /> Copy
      </Button>
    </div>
  )
}

function Step({ title, done, children }: { title: string; done: boolean; children: ReactNode }) {
  const Icon = done ? CircleCheck : CircleDashed
  return (
    <li className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-2 gap-y-1">
      <Icon
        aria-hidden="true"
        className={done ? 'mt-0.5 size-4 text-success' : 'mt-0.5 size-4 text-muted-foreground'}
      />
      <span className="flex items-center justify-between gap-2 font-medium">
        {title}
        <span className={done ? 'text-sm text-success' : 'text-sm text-muted-foreground'}>
          {done ? 'Done' : 'To do'}
        </span>
      </span>
      <div className="col-start-2 grid grid-cols-[minmax(0,1fr)] gap-2 text-sm">{children}</div>
    </li>
  )
}

/** The first client that has dclean, else the first with a config file, else Claude Code. */
function firstPick(clients: readonly McpClient[]): string | undefined {
  const by = (state: McpDetectState) => clients.find((c) => c.detected.state === state)?.id
  return by('registered') ?? by('not_registered') ?? clients[0]?.id
}

function AddToClient({ client }: { client: McpClient }) {
  const queryClient = useQueryClient()
  const [plan, setPlan] = useState<McpWritePlan | null>(null)
  const preview = useMutation({
    mutationFn: () => api.planMcpClientWrite(client.id),
    onSuccess: setPlan,
  })
  const write = useMutation({
    mutationFn: (p: McpWritePlan) => api.writeMcpClient(p.client, p.diff),
    onSuccess: (p) => {
      toast(
        p.backup === null ? `Wrote ${p.path}.` : `Wrote ${p.path}. The old file is in ${p.backup}.`,
      )
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['mcp_clients'] }),
  })
  const error = preview.error ?? write.error
  return (
    <>
      <Button
        variant="outline"
        size="sm"
        className="w-fit"
        disabled={preview.isPending}
        onClick={() => preview.mutate()}
      >
        Add to this client
      </Button>
      {error !== null && <p className="text-destructive">{error.message}</p>}
      <AlertDialog
        open={plan !== null}
        onOpenChange={(open) => {
          if (!open) {
            setPlan(null)
          }
        }}
      >
        <AlertDialogContent className="sm:max-w-2xl">
          <AlertDialogHeader>
            <AlertDialogTitle>Add dclean to {client.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              This change goes into {plan?.path}. The other lines and servers stay as they are.
              {plan?.backup != null && ` The old file is kept in ${plan.backup}.`}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <pre
            aria-label="Diff"
            className="max-h-80 overflow-auto rounded-lg border bg-muted p-2 font-mono text-xs"
          >
            {plan?.diff}
          </pre>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                if (plan !== null) {
                  write.mutate(plan)
                }
                setPlan(null)
              }}
            >
              Write the change
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}

function ClientSetup({ client }: { client: McpClient }) {
  const { file, detected } = client
  return (
    <>
      <p>
        Follow the{' '}
        <a
          href={client.docs_url}
          target="_blank"
          rel="noreferrer"
          className="text-info underline-offset-4 hover:underline"
        >
          {client.name} docs
        </a>
        . {detected.path !== null && `${DETECTED[detected.state]}: ${detected.path}.`}
        {detected.reason !== null && ` ${detected.reason}.`}
      </p>
      {client.command !== null && (
        <>
          <p>Run this command:</p>
          <CopyBlock text={client.command} what="command" />
        </>
      )}
      {file !== null && (
        <>
          <p>
            {client.command === null ? 'Add this to' : 'The command writes this to'}{' '}
            <span className="font-mono wrap-anywhere">{file.macos_path}</span>
            {file.linux_path !== file.macos_path && (
              <>
                {' '}
                on macOS, or <span className="font-mono wrap-anywhere">{file.linux_path}</span> on
                Linux
              </>
            )}{' '}
            ({file.format.toUpperCase()}, {file.scope} scope):
          </p>
          <CopyBlock text={file.snippet} what="snippet" />
          {file.writable && detected.state !== 'registered' && <AddToClient client={client} />}
        </>
      )}
      {client.command === null && file === null && (
        <p>
          Its docs do not give one config file. Add a stdio server named dclean that runs the full
          path of dclean with the argument mcp.
        </p>
      )}
    </>
  )
}

function linkNote({ config, link_live }: McpStatus): string {
  if (link_live) {
    return 'The GUI link is live: an AI client can drive this window.'
  }
  if (config.enabled !== true || config.gui_link === false) {
    return 'The GUI link is off. Turn on the MCP server and the GUI link, then open the app again.'
  }
  return 'No app answers on the GUI link now. Open the app again to start it.'
}

function connection(last: McpStats['last_call']): string {
  if (last === null) {
    return 'No call yet. Restart the client and ask it to list the dclean rules.'
  }
  const failed = last.ok ? '' : ', and it failed'
  return `The last call was ${last.tool} on ${formatTime(last.at)}${failed}.`
}

/** The four steps that connect an MCP client to dclean, each with its state. */
export function McpSetup({ status, stats }: { status: McpStatus; stats: McpStats }) {
  const clients = useQuery(mcpClientsQuery).data
  const [picked, setPicked] = useState<string>()
  const id = picked ?? (clients === undefined ? undefined : firstPick(clients))
  const client = clients?.find((c) => c.id === id)
  const last = stats.last_call
  return (
    <ol className="grid grid-cols-[minmax(0,1fr)] gap-4">
      <Step title="1. Turn on the server" done={status.config.enabled === true}>
        <p>
          {status.config.enabled === true
            ? 'The MCP server is on.'
            : 'Turn on MCP server in Settings.'}
        </p>
      </Step>
      <Step title="2. Pick the client" done={client !== undefined}>
        {clients === undefined ? (
          <p className="text-muted-foreground">Reading the config files of the MCP clients.</p>
        ) : (
          <div
            role="group"
            aria-label="MCP client"
            className="grid grid-cols-2 gap-1 narrow:grid-cols-1"
          >
            {clients.map((c) => (
              <Button
                key={c.id}
                variant={c.id === id ? 'secondary' : 'ghost'}
                size="sm"
                aria-pressed={c.id === id}
                className="justify-between"
                onClick={() => setPicked(c.id)}
              >
                <span>{c.name}</span>
                <span
                  className={
                    c.detected.state === 'registered' ? 'text-success' : 'text-muted-foreground'
                  }
                >
                  {DETECTED[c.detected.state]}
                </span>
              </Button>
            ))}
          </div>
        )}
      </Step>
      <Step title="3. Add dclean" done={client?.detected.state === 'registered'}>
        {!status.binary.startsWith('/') && (
          <p className="text-primary">
            dclean cannot find the full path of the dclean CLI, so the commands use the bare name
            dclean. A desktop client may not have your PATH: install the CLI in ~/.local/bin first.
          </p>
        )}
        {client === undefined ? (
          <p className="text-muted-foreground">Pick a client first.</p>
        ) : (
          <ClientSetup client={client} />
        )}
      </Step>
      <Step title="4. Check the connection" done={last !== null}>
        <p>{connection(last)}</p>
        <p className={status.link_live ? undefined : 'text-muted-foreground'}>{linkNote(status)}</p>
      </Step>
    </ol>
  )
}
