import type { TreeEntry } from '@dclean/api'

import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes } from '@/lib/format'

import { pointAnchor, type MenuAnchor } from './menu-anchor'
import { squarify } from './squarify'

export type ColorBy = 'cleanable' | 'eco'

const WIDTH = 960
const HEIGHT = 600
/** ponytail: the largest 300 children get a tile; smaller ones are too thin to see or click. */
const MAX_TILES = 300
const LABEL_MIN_W = 90
const LABEL_MIN_H = 40
const CHAR_W = 7

function tileColor(entry: TreeEntry, colorBy: ColorBy): string {
  if (colorBy === 'eco') {
    return ecoColor(entry.cleanable_bytes > 0 ? (entry.ecosystem ?? null) : null)
  }
  const share = entry.size > 0 ? Math.min(1, entry.cleanable_bytes / entry.size) : 0
  return `color-mix(in oklab, var(--color-primary) ${Math.round(share * 100)}%, var(--color-mark-other))`
}

function clip(name: string, width: number): string {
  const max = Math.floor((width - 20) / CHAR_W)
  return name.length > max ? `${name.slice(0, Math.max(1, max - 1))}…` : name
}

/**
 * The children of the current folder as a squarified treemap. A click on a folder opens it, and a
 * right click opens its actions. The list beside it is the keyboard path to the same folders and
 * actions, so the tiles stay out of the tab order.
 */
function TreemapTiles({
  entries,
  label,
  colorBy,
  activeNode,
  onOpen,
  onMenu,
}: {
  entries: TreeEntry[]
  label: string
  colorBy: ColorBy
  activeNode: number | null
  onOpen: (entry: TreeEntry) => void
  onMenu: (entry: TreeEntry, anchor: MenuAnchor) => void
}) {
  const tiles = squarify(entries.slice(0, MAX_TILES), (entry) => entry.size, {
    x: 0,
    y: 0,
    w: WIDTH,
    h: HEIGHT,
  })

  return (
    <svg
      role="img"
      aria-label={label}
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      className="aspect-[16/10] h-auto w-full"
    >
      {tiles.map(({ item, x, y, w, h }) => (
        <g
          key={item.node}
          onClick={() => onOpen(item)}
          onContextMenu={(event) => {
            event.preventDefault()
            onMenu(item, pointAnchor(event))
          }}
          className={item.is_dir ? 'cursor-pointer hover:opacity-85' : undefined}
        >
          <title>
            {`${item.name}: ${formatBytes(item.size)}, ${item.cleanable_bytes > 0 ? formatBytes(item.cleanable_bytes) : 'nothing'} cleanable`}
          </title>
          <rect
            x={x}
            y={y}
            width={w}
            height={h}
            rx={3}
            style={{ fill: tileColor(item, colorBy) }}
            className={
              item.node === activeNode ? 'stroke-foreground stroke-2' : 'stroke-card stroke-2'
            }
          />
          {w > LABEL_MIN_W && h > LABEL_MIN_H && (
            <>
              <text x={x + 8} y={y + 18} className="pointer-events-none fill-card text-xs">
                {clip(item.name, w)}
              </text>
              <text
                x={x + 8}
                y={y + 34}
                className="pointer-events-none fill-card font-mono text-[11px]"
              >
                {formatBytes(item.size)}
              </text>
            </>
          )}
        </g>
      ))}
    </svg>
  )
}

/** TreemapTiles in a boundary, so a failure stays in this panel. */
export function Treemap(props: Parameters<typeof TreemapTiles>[0]) {
  return (
    <Boundary resetKey={props.label}>
      <TreemapTiles {...props} />
    </Boundary>
  )
}
