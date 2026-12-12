import type { Grafted, ImportedScan, PathCrumb } from '@dclean/api'

import { NoScan } from '@/features/shell/NoScan'

import { Crumbs } from './Crumbs'
import { ExplorerOptions, FolderHistoryButtons, FolderRule } from './ExplorerParts'
import { ExportScan, ImportedNote, OpenScanExport } from './ScanFile'
import type { TreemapMode } from './treemap-mode'

/**
 * Back and forward, the path, the folder actions, the view options, Export scan and Open export,
 * the mark of an open scan export, and the folder that the scan copied from the scan before it.
 * An export has no folder action.
 */
export function ExplorerHeader(props: {
  crumbs: PathCrumb[]
  folder: string | null
  imported: ImportedScan | null
  grafted: Grafted | null
  artifactsOnly: boolean
  onArtifactsOnly: (value: boolean) => void
  mode: TreemapMode
  onMode: (value: TreemapMode) => void
  depth: number
  onDepth: (value: number) => void
  onBack: (() => void) | null
  onForward: (() => void) | null
  onCrumb: (node: number) => void
}) {
  return (
    <>
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="sr-only">Explorer</h1>
        <FolderHistoryButtons onBack={props.onBack} onForward={props.onForward} />
        <Crumbs crumbs={props.crumbs} onCrumb={props.onCrumb} />
        <div className="flex-1" />
        {props.imported === null && <FolderRule path={props.folder} />}
        <ExplorerOptions
          artifactsOnly={props.artifactsOnly}
          onArtifactsOnly={props.onArtifactsOnly}
          mode={props.mode}
          onMode={props.onMode}
          depth={props.depth}
          onDepth={props.onDepth}
        />
        <ExportScan root={props.crumbs[0]?.name ?? ''} />
        <OpenScanExport />
      </div>
      {props.imported !== null && <ImportedNote imported={props.imported} />}
      {props.grafted !== null && <GraftedNote grafted={props.grafted} />}
    </>
  )
}

/** "3 minutes ago" for an RFC 3339 time. */
function minutesAgo(time: string): string {
  const minutes = Math.max(0, Math.round((Date.now() - Date.parse(time)) / 60_000))
  if (minutes === 0) {
    return 'less than a minute ago'
  }
  return minutes === 1 ? '1 minute ago' : `${minutes} minutes ago`
}

/** The folder that the scan copied from the scan before it, and the age of that scan. */
function GraftedNote({ grafted }: { grafted: Grafted }) {
  return (
    <p className="m-0 rounded-lg border border-info/40 bg-info/10 px-4 py-3 text-sm">
      <span className="measured wrap-anywhere">{grafted.path}</span> comes from the scan of{' '}
      <time dateTime={grafted.scanned_at}>{minutesAgo(grafted.scanned_at)}</time>: this scan did not
      read it again. Rescan to read it.
    </p>
  )
}

/** The explorer without scan results, with Open export. */
export function ExplorerNoScan() {
  return (
    <div className="grid justify-items-start gap-4">
      <NoScan />
      <OpenScanExport />
    </div>
  )
}
