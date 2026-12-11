import type { TreeEntry } from '@dclean/api'
import { useQueries } from '@tanstack/react-query'
import { useEffect, useRef, type KeyboardEvent } from 'react'

import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes } from '@/lib/format'

import { pointAnchor, type MenuAnchor } from './menu-anchor'
import { HEAD_H, isDirection, nestedTiles, nextTile, type Tile } from './nested-treemap'
import { childrenQuery } from './queries'

export type ColorBy = 'cleanable' | 'eco'

const BOX = { x: 0, y: 0, w: 960, h: 600 }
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

/** The children of `nodes` as they load. A failed read shows the folder with no level inside. */
function useChildren(nodes: number[]): (node: number) => TreeEntry[] | undefined {
  return useQueries({
    queries: nodes.map((node) => ({ ...childrenQuery(node), throwOnError: false })),
    combine: (results) => {
      const byNode = new Map(nodes.map((node, index) => [node, results[index]?.data]))
      return (node: number) => byNode.get(node)
    },
  })
}

/**
 * The tiles of `depth` levels below the folder. Each level needs the children of the level above
 * it, so the levels load in rounds: three rounds cover the depth of 3.
 */
function useTiles(entries: TreeEntry[], depth: number): Tile[] {
  // The first round knows no children yet.
  const first = useChildren([])
  const second = useChildren(nestedTiles(entries, first, depth, BOX).looked)
  const third = useChildren(nestedTiles(entries, second, depth, BOX).looked)
  return nestedTiles(entries, third, depth, BOX).tiles
}

/** The box, the tooltip, and the label of a tile. */
function TileShape({ tile, colorBy, active }: { tile: Tile; colorBy: ColorBy; active: boolean }) {
  const { x, y, w, h, entry } = tile
  return (
    <>
      <title>
        {`${entry.name}: ${formatBytes(entry.size)}, ${entry.cleanable_bytes > 0 ? formatBytes(entry.cleanable_bytes) : 'nothing'} cleanable`}
      </title>
      <rect
        x={x}
        y={y}
        width={w}
        height={h}
        rx={3}
        style={{ fill: tileColor(tile.paint, colorBy) }}
        className={`group-focus-visible:stroke-foreground group-focus-visible:stroke-4 ${
          active ? 'stroke-foreground stroke-2' : 'stroke-card stroke-2'
        }`}
      />
      <TileLabel tile={tile} />
    </>
  )
}

function TileLabel({ tile }: { tile: Tile }) {
  const { x, y, w, h, entry } = tile
  if (tile.nested) {
    const size = formatBytes(entry.size)
    return w > LABEL_MIN_W ? (
      <text x={x + 6} y={y + HEAD_H - 5} className="pointer-events-none fill-card text-xs">
        <tspan>{clip(entry.name, w - (size.length + 2) * CHAR_W)}</tspan>
        <tspan dx={8} className="font-mono text-[11px]">
          {size}
        </tspan>
      </text>
    ) : null
  }
  if (w <= LABEL_MIN_W || h <= LABEL_MIN_H) {
    return null
  }
  return (
    <>
      <text x={x + 8} y={y + 18} className="pointer-events-none fill-card text-xs">
        {clip(entry.name, w)}
      </text>
      <text x={x + 8} y={y + 34} className="pointer-events-none fill-card font-mono text-[11px]">
        {formatBytes(entry.size)}
      </text>
    </>
  )
}

/**
 * The children of the current folder as a squarified treemap, with `depth` levels. Each tile
 * takes focus: the arrow keys move to the nearest tile of the same level, Enter or a click opens
 * a folder, and Backspace goes up one folder. A right click on a tile of the first level opens
 * its actions. When `focusNode` is set, its tile, or else the first tile, takes the focus, and
 * `onFocused` clears it.
 */
function TreemapTiles({
  entries,
  label,
  colorBy,
  depth,
  activeNode,
  focusNode,
  onFocused,
  onOpen,
  onEnter,
  onUp,
  onMenu,
}: {
  entries: TreeEntry[]
  label: string
  colorBy: ColorBy
  depth: number
  activeNode: number | null
  focusNode: number | null
  onFocused: () => void
  onOpen: (entry: TreeEntry) => void
  onEnter: (entry: TreeEntry) => void
  onUp: () => void
  onMenu: (entry: TreeEntry, anchor: MenuAnchor) => void
}) {
  const tiles = useTiles(entries, depth)
  const svg = useRef<SVGSVGElement>(null)
  const tileAt = (selector: string) => svg.current?.querySelector<SVGGElement>(selector)

  // A folder opened from the keyboard gives the focus to a tile once. A tile that loads later
  // does not take it.
  useEffect(() => {
    if (focusNode !== null) {
      ;(tileAt(`[data-node="${focusNode}"]`) ?? tileAt('[data-node]'))?.focus()
      onFocused()
    }
  })

  const onKeyDown = (event: KeyboardEvent, tile: Tile) => {
    if (isDirection(event.key) && !event.altKey) {
      const next = nextTile(tiles, tile, event.key)
      if (next !== undefined) {
        tileAt(`[data-index="${tiles.indexOf(next)}"]`)?.focus()
      }
    } else if (event.key === 'Enter' || event.key === ' ') {
      if (tile.entry.is_dir) {
        onEnter(tile.entry)
      }
    } else if (event.key === 'Backspace') {
      onUp()
    } else {
      return
    }
    event.preventDefault()
  }

  return (
    <svg
      ref={svg}
      role="group"
      aria-label={label}
      viewBox={`0 0 ${BOX.w} ${BOX.h}`}
      className="aspect-[16/10] h-auto w-full"
    >
      {tiles.map((tile, index) => {
        const { entry } = tile
        return (
          <g
            key={entry.node}
            data-index={index}
            data-node={entry.node}
            role={entry.is_dir ? 'button' : 'img'}
            tabIndex={0}
            aria-label={`${entry.name}, ${formatBytes(entry.size)}`}
            onClick={() => onOpen(entry)}
            onKeyDown={(event) => onKeyDown(event, tile)}
            onContextMenu={(event) => {
              event.preventDefault()
              if (tile.level === 1) {
                onMenu(entry, pointAnchor(event))
              }
            }}
            className={`group outline-none ${entry.is_dir ? 'cursor-pointer hover:opacity-85' : ''}`}
          >
            <TileShape tile={tile} colorBy={colorBy} active={entry.node === activeNode} />
          </g>
        )
      })}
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
