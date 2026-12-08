import { api, type RuleImportCheck } from '@dclean/api'
import { Button, buttonVariants } from '@dclean/ui/components/button'
import { Checkbox } from '@dclean/ui/components/checkbox'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@dclean/ui/components/dialog'
import { useMutation } from '@tanstack/react-query'
import { useState } from 'react'

import { ORIGIN_LABEL } from './filters'
import { useRuleChange } from './rule-actions'

/** The largest rule file, as `MAX_RULES_TEXT` in `crates/core/src/user_rules.rs`. */
const MAX_RULES_TEXT = 1024 * 1024

/** The text of the picked files, each after a comment with its name. Refuses a file over 1 MiB. */
async function readFiles(files: File[]): Promise<string> {
  const large = files.find((file) => file.size > MAX_RULES_TEXT)
  if (large !== undefined) {
    throw new Error(`${large.name} has ${large.size} bytes, more than the limit of 1.0 MiB`)
  }
  const texts = await Promise.all(files.map((file) => file.text()))
  return files
    .map((file, i) => `# ${file.name}\n${texts[i]}${texts[i].endsWith('\n') ? '' : '\n'}`)
    .join('\n')
}

function plural(count: number, word: string) {
  return `${count} ${word}${count === 1 ? '' : 's'}`
}

function CheckLine({ check }: { check: RuleImportCheck }) {
  return (
    <li className="grid gap-0.5">
      <span>
        {check.status === 'new' && <span className="text-success">New</span>}
        {check.status === 'replaces' && (
          <span className="text-primary">
            Replaces the {ORIGIN_LABEL[check.replaces ?? 'custom'].toLowerCase()} rule
          </span>
        )}
        {check.status === 'invalid' && <span className="text-destructive">Invalid</span>}{' '}
        <span className="font-mono">{check.id}</span> {check.name}
      </span>
      {check.reason !== null && <span className="text-xs text-destructive">{check.reason}</span>}
    </li>
  )
}

/** The check of each rule, the choice to import only the valid rules, and the confirm question. */
function ImportPreview(props: {
  checks: RuleImportCheck[]
  onlyValid: boolean
  onOnlyValid: (value: boolean) => void
  confirming: boolean
}) {
  const valid = props.checks.filter((c) => c.status !== 'invalid')
  const invalid = props.checks.length - valid.length
  const replaced = valid.filter((c) => c.status === 'replaces').length
  return (
    <>
      <ul aria-label="Import preview" className="m-0 grid gap-1 p-0 text-sm">
        {props.checks.map((check, i) => (
          // oxlint-disable-next-line react/no-array-index-key -- the list is fixed per preview, and ids can repeat
          <CheckLine key={i} check={check} />
        ))}
      </ul>
      {invalid > 0 && valid.length > 0 && (
        <label className="inline-flex cursor-pointer items-center gap-2 text-sm">
          <Checkbox
            // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
            checked={props.onlyValid}
            onCheckedChange={props.onOnlyValid}
          />
          Import only the valid rules
        </label>
      )}
      {props.confirming && (
        <p role="status" className="m-0 text-sm">
          Save {plural(valid.length, 'rule')} to rules.d
          {replaced > 0 && `, which replaces ${plural(replaced, 'existing rule')}`}
          {invalid > 0 && `, and skip ${plural(invalid, 'invalid rule')}`}?
        </p>
      )}
    </>
  )
}

/** The button of each step: check the text, import, then confirm. */
function ImportButtons(props: {
  step: 'check' | 'import' | 'confirm'
  disabled: boolean
  onBack: () => void
}) {
  if (props.step === 'check') {
    return (
      <Button type="submit" disabled={props.disabled}>
        Check
      </Button>
    )
  }
  if (props.step === 'import') {
    return (
      <Button
        type="submit"
        disabled={props.disabled}
        title={props.disabled ? 'Fix or remove the invalid rules first' : undefined}
      >
        Import
      </Button>
    )
  }
  return (
    <>
      <Button type="button" variant="outline" onClick={props.onBack}>
        Back
      </Button>
      <Button type="submit" disabled={props.disabled}>
        Confirm import
      </Button>
    </>
  )
}

function ImportError({ error, prefix = '' }: { error: Error | null; prefix?: string }) {
  if (error === null) {
    return null
  }
  return (
    <p role="alert" className="m-0 text-sm text-destructive">
      {prefix}
      {error.message}
    </p>
  )
}

function FilePicker({ onPick }: { onPick: (files: File[]) => void }) {
  return (
    <input
      type="file"
      accept=".toml"
      multiple
      aria-label="Rule files"
      className="text-sm file:mr-3 file:rounded-md file:border file:border-input file:bg-transparent file:px-2.5 file:py-1 file:text-sm hover:file:bg-muted focus-visible:outline-2 focus-visible:outline-ring"
      onChange={(event) => {
        const files = [...(event.target.files ?? [])]
        event.target.value = ''
        if (files.length > 0) {
          onPick(files)
        }
      }}
    />
  )
}

/**
 * Imports rules from pasted TOML or from `.toml` files. dclean checks every rule first and shows
 * the result of each one; nothing is saved to rules.d before the user confirms.
 */
export function ImportRules() {
  const [open, setOpen] = useState(false)
  const [text, setText] = useState('')
  const [onlyValid, setOnlyValid] = useState(false)
  const [confirming, setConfirming] = useState(false)
  const check = useMutation({ mutationFn: (input: string) => api.previewRuleImport(input) })
  const save = useRuleChange(
    (input: { text: string; onlyValid: boolean }) => api.importRules(input.text, input.onlyValid),
    () => 'Imported the rules. Rescan to see what they find.',
  )
  const edit = (next: string) => {
    setText(next)
    setOnlyValid(false)
    setConfirming(false)
    check.reset()
    save.reset()
  }
  const picker = useMutation({
    mutationFn: readFiles,
    onSuccess: (picked) => {
      edit(picked)
      check.mutate(picked)
    },
  })
  const checks = check.variables === text ? check.data : undefined
  const valid = checks?.filter((c) => c.status !== 'invalid').length ?? 0
  const canImport = valid > 0 && (valid === checks?.length || onlyValid)
  let step: 'check' | 'import' | 'confirm' = 'check'
  if (checks !== undefined) {
    step = confirming ? 'confirm' : 'import'
  }
  const disabled = {
    check: text.trim() === '' || check.isPending,
    import: !canImport,
    confirm: save.isPending,
  }[step]
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        edit('')
      }}
    >
      <DialogTrigger className={buttonVariants({ variant: 'outline' })}>Import TOML</DialogTrigger>
      <DialogContent className="sm:max-w-xl">
        <form
          className="grid gap-4"
          onSubmit={(event) => {
            event.preventDefault()
            if (step === 'check') {
              check.mutate(text)
            } else if (step === 'confirm') {
              save.mutate({ text, onlyValid }, { onSuccess: () => setOpen(false) })
            } else {
              setConfirming(true)
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>Import rules</DialogTitle>
            <DialogDescription>
              Choose .toml files or paste one or more [[rule]] tables, as in a file of rules.d.
              dclean checks every rule and saves nothing before you confirm.
            </DialogDescription>
          </DialogHeader>
          <FilePicker onPick={(files) => picker.mutate(files)} />
          <textarea
            aria-label="Rule TOML"
            className="min-h-48 w-full rounded-lg border border-input bg-transparent p-2.5 font-mono text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 dark:bg-input/30"
            value={text}
            onChange={(event) => {
              picker.reset()
              edit(event.target.value)
            }}
          />
          <ImportError error={picker.error} />
          <ImportError error={check.error} prefix="The text is not a valid rule file: " />
          {checks !== undefined && (
            <ImportPreview
              checks={checks}
              onlyValid={onlyValid}
              onOnlyValid={(next) => {
                setOnlyValid(next)
                setConfirming(false)
              }}
              confirming={confirming}
            />
          )}
          <ImportError error={save.error} />
          <DialogFooter>
            <ImportButtons step={step} disabled={disabled} onBack={() => setConfirming(false)} />
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
