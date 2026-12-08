import type { ImportedScan, PathCrumb } from '@dclean/api'

import { NoScan } from '@/features/shell/NoScan'

import { Crumbs, ExplorerOptions, FolderRule } from './ExplorerParts'
import { ExportScan, ImportedNote, OpenScanExport } from './ScanFile'
import type { ColorBy } from './Treemap'

/**
 * The path, the folder actions, the view options, Export scan and Open export, and the mark of an
 * open scan export. An export has no folder action.
 */
export function ExplorerHeader(props: {
  crumbs: PathCrumb[]
  folder: string | null
  imported: ImportedScan | null
  artifactsOnly: boolean
  onArtifactsOnly: (value: boolean) => void
  colorBy: ColorBy
  onColorBy: (value: ColorBy) => void
}) {
  return (
    <>
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="sr-only">Explorer</h1>
        <Crumbs crumbs={props.crumbs} />
        <div className="flex-1" />
        {props.imported === null && <FolderRule path={props.folder} />}
        <ExplorerOptions
          artifactsOnly={props.artifactsOnly}
          onArtifactsOnly={props.onArtifactsOnly}
          colorBy={props.colorBy}
          onColorBy={props.onColorBy}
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
