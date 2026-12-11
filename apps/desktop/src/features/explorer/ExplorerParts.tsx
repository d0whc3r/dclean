import type { PathCrumb, TreeEntry } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { Segmented } from '@dclean/ui/patterns/segmented'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, ArrowRight, ChevronRight } from 'lucide-react'
import { Fragment } from 'react'

import { RuleCell, Swatch } from '@/components/data'
import { NewRuleFromFolder } from '@/features/rules/NewRuleFromFolder'

import { AGES, type TreemapMode } from './treemap-mode'

/** The path of the folder. A click on a folder above notes a new visit with `onCrumb`. */
export function Crumbs({
  crumbs,
  onCrumb,
}: {
  crumbs: PathCrumb[]
  onCrumb: (node: number) => void
}) {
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
              onClick={() => onCrumb(crumb.node)}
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

/** Back and forward through the folders that the Explorer showed, also with Alt+Left and Alt+Right. */
export function FolderHistoryButtons({
  onBack,
  onForward,
}: {
  onBack: (() => void) | null
  onForward: (() => void) | null
}) {
  return (
    <div className="flex items-center gap-1">
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Back"
        title={onBack === null ? 'No earlier folder' : 'Back (Alt+Left)'}
        disabled={onBack === null}
        onClick={onBack ?? undefined}
      >
        <ArrowLeft aria-hidden="true" />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Forward"
        title={onForward === null ? 'No later folder' : 'Forward (Alt+Right)'}
        disabled={onForward === null}
        onClick={onForward ?? undefined}
      >
        <ArrowRight aria-hidden="true" />
      </Button>
    </div>
  )
}

/** "New rule from this folder" for the folder at `path`, once its path is known. */
export function FolderRule({ path }: { path: string | null }) {
  return path === null ? null : <NewRuleFromFolder path={path} />
}

/** The hatch of the cleanable share, as the treemap draws it. */
function HatchKey() {
  return (
    <span className="inline-flex items-center gap-2 whitespace-nowrap">
      <Swatch
        color="repeating-linear-gradient(-45deg, var(--color-hatch) 0 1.5px, var(--color-mark-other) 1.5px 4px)"
        className="size-3"
      />
      Cleanable share
    </span>
  )
}

/** The colors of the treemap, and its hatch. */
export function TreemapKey({ mode, entries }: { mode: TreemapMode; entries: TreeEntry[] }) {
  if (mode.color === 'age') {
    return (
      <>
        <span>Last write:</span>
        {AGES.map((age) => (
          <span key={age.id} className="inline-flex items-center gap-2 whitespace-nowrap">
            <Swatch color={`var(--color-age-${age.id})`} />
            {age.label}
          </span>
        ))}
        <HatchKey />
      </>
    )
  }
  const ecosystems = new Set(
    entries.flatMap((entry) =>
      entry.cleanable_bytes > 0 && entry.ecosystem != null ? [entry.ecosystem] : [],
    ),
  )
  return (
    <>
      {[...ecosystems].map((ecosystem) => (
        <RuleCell key={ecosystem} ecosystem={ecosystem} />
      ))}
      <RuleCell ecosystem={null}>No artifacts</RuleCell>
      <HatchKey />
    </>
  )
}

const AREA_OPTIONS = [
  { value: 'size', label: 'Size' },
  { value: 'files', label: 'File count' },
] as const

const COLOR_OPTIONS = [
  { value: 'eco', label: 'Ecosystem' },
  { value: 'age', label: 'Last write' },
] as const

const DEPTH_OPTIONS = [
  { value: '1', label: '1 level' },
  { value: '2', label: '2 levels' },
  { value: '3', label: '3 levels' },
] as const

/** The filter to folders with artifacts, the area and color of the treemap tiles, and its depth. */
export function ExplorerOptions(props: {
  artifactsOnly: boolean
  onArtifactsOnly: (value: boolean) => void
  mode: TreemapMode
  onMode: (value: TreemapMode) => void
  depth: number
  onDepth: (value: number) => void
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
        label="Tile area"
        value={props.mode.area}
        options={AREA_OPTIONS}
        onValueChange={(area) => props.onMode({ ...props.mode, area })}
      />
      <Segmented
        label="Color tiles by"
        value={props.mode.color}
        options={COLOR_OPTIONS}
        onValueChange={(color) => props.onMode({ ...props.mode, color })}
      />
      <Segmented
        label="Treemap depth"
        value={String(props.depth)}
        options={DEPTH_OPTIONS}
        onValueChange={(value) => props.onDepth(Number(value))}
      />
    </>
  )
}
