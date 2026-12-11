import type { ImportedScan, PathCrumb } from '@dclean/api'

import { NoScan } from '@/features/shell/NoScan'

import { Crumbs, ExplorerOptions, FolderHistoryButtons, FolderRule } from './ExplorerParts'
import { ExportScan, ImportedNote, OpenScanExport } from './ScanFile'
import type { ColorBy } from './Treemap'

/**
 * Back and forward, the path, the folder actions, the view options, Export scan and Open export,
 * and the mark of an open scan export. An export has no folder action.
 */
export function ExplorerHeader(props: {
  crumbs: PathCrumb[]
  folder: string | null
  imported: ImportedScan | null
  artifactsOnly: boolean
  onArtifactsOnly: (value: boolean) => void
  colorBy: ColorBy
  onColorBy: (value: ColorBy) => void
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
          colorBy={props.colorBy}
          onColorBy={props.onColorBy}
          depth={props.depth}
          onDepth={props.onDepth}
        />
        <ExportScan root={props.crumbs[0]?.name ?? ''} />
        <OpenScanExport />
      </div>
      {props.imported !== null && <ImportedNote imported={props.imported} />}
    </>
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
