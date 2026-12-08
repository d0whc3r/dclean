import type { PathCrumb, TreeEntry } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { Segmented } from '@dclean/ui/patterns/segmented'
import { Link } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { Fragment } from 'react'

import { RuleCell, StateBlock } from '@/components/data'
import { NewRuleFromFolder } from '@/features/rules/NewRuleFromFolder'

import type { ColorBy } from './Treemap'

export function Crumbs({ crumbs }: { crumbs: PathCrumb[] }) {
  return (
    <nav aria-label="Path" className="flex min-w-0 flex-wrap items-center gap-1">
      {crumbs.map((crumb, index) => (
        <Fragment key={crumb.node}>
          {index > 0 && (
            <ChevronRight aria-hidden="true" className="size-3 text-muted-foreground" />
          )}
          {index === crumbs.length - 1 ? (
            <span aria-current="page" className="measured">
              {crumb.name}
            </span>
          ) : (
            <Link
              to="/explorer"
              search={{ node: crumb.node }}
              className="measured text-muted-foreground no-underline hover:text-foreground"
            >
              {crumb.name}
            </Link>
          )}
        </Fragment>
      ))}
    </nav>
  )
}

/** "New rule from this folder" for the folder at `path`, once its path is known. */
export function FolderRule({ path }: { path: string | null }) {
  return path === null ? null : <NewRuleFromFolder path={path} />
}

export function TreemapKey({ colorBy, entries }: { colorBy: ColorBy; entries: TreeEntry[] }) {
  if (colorBy === 'cleanable') {
    return (
      <>
        <span>Nothing to clean</span>
        <span className="h-2 w-36 rounded-[2px] bg-linear-to-r from-mark-other to-primary" />
        <span>All of it can be cleaned</span>
      </>
    )
  }
  const ecosystems = new Set(
    entries.flatMap((entry) =>
      entry.cleanable_bytes > 0 && entry.ecosystem !== null ? [entry.ecosystem] : [],
    ),
  )
  return (
    <>
      {[...ecosystems].map((ecosystem) => (
        <RuleCell key={ecosystem} ecosystem={ecosystem} />
      ))}
      <RuleCell ecosystem={null}>No artifacts</RuleCell>
    </>
  )
}

export function Kbd({ children }: { children: string }) {
  return (
    <kbd className="rounded border border-input bg-muted px-1 py-0.5 font-mono text-xs text-foreground/80">
      {children}
    </kbd>
  )
}

/** The explorer of a node that the last scan does not have, for example after a new scan. */
export function MissingFolder({ message }: { message: string }) {
  return (
    <Card className="p-0">
      <StateBlock>
        <h2 className="text-lg">This folder is not in the last scan</h2>
        <p className="text-muted-foreground">{message}</p>
        <Link to="/explorer" search={{}} className="text-foreground/80 underline">
          Back to the scan root
        </Link>
      </StateBlock>
    </Card>
  )
}

const COLOR_OPTIONS = [
  { value: 'cleanable', label: 'Cleanable share' },
  { value: 'eco', label: 'Ecosystem' },
] as const

/** The filter to folders with artifacts and the color of the treemap tiles. */
export function ExplorerOptions(props: {
  artifactsOnly: boolean
  onArtifactsOnly: (value: boolean) => void
  colorBy: ColorBy
  onColorBy: (value: ColorBy) => void
}) {
  return (
    <>
      <label className="inline-flex cursor-pointer items-center gap-2 text-foreground/80">
        <Checkbox
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={props.artifactsOnly}
          onCheckedChange={props.onArtifactsOnly}
        />
        Only folders with artifacts
      </label>
      <Segmented
        label="Color tiles by"
        value={props.colorBy}
        options={COLOR_OPTIONS}
        onValueChange={props.onColorBy}
      />
    </>
  )
}
