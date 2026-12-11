import type { TreeEntry } from '@dclean/api'
import { useQueries } from '@tanstack/react-query'
import { useEffect, useRef, type KeyboardEvent } from 'react'

import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes, formatCount } from '@/lib/format'

import { pointAnchor, type MenuAnchor } from './menu-anchor'
import { HEAD_H, isDirection, nestedTiles, nextTile, type Tile } from './nested-treemap'
import { childrenQuery } from './queries'
import { AGES, type TreemapMode } from './treemap-mode'

const HATCH_ID = 'treemap-hatch'

const BOX = { x: 0, y: 0, w: 960, h: 600 }
const LABEL_MIN_W = 90
const LABEL_MIN_H = 40
const CHAR_W = 7

const DAY = 86_400

function weightOf(area: TreemapMode['area']): (entry: TreeEntry) => number {
  return area === 'files' ? (entry) => entry.files : (entry) => entry.size
}

/** The ecosystem of the paint entry, or the age of the newest write in the tile. */
function tileColor(tile: Tile, color: TreemapMode['color']): string {
  if (color === 'eco') {
    const { paint } = tile
    return ecoColor(paint.cleanable_bytes > 0 ? (paint.ecosystem ?? null) : null)
  }
  const newest = tile.entry.newest_mtime
  // An unknown write takes the color of the oldest step, and the legend names them together.
  if (newest == null) {
    return 'var(--color-age-older)'
  }
  const days = (Date.now() / 1000 - newest) / DAY
  return `var(--color-age-${AGES.find((step) => days < step.days)?.id ?? 'older'})`
}

/** The cleanable share of the paint entry, from 0 to 1. */
function cleanableShare({ paint }: Tile): number {
  return paint.size > 0 ? Math.min(1, paint.cleanable_bytes / paint.size) : 0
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
function useTiles(entries: TreeEntry[], depth: number, weight: (entry: TreeEntry) => number) {
  // The first round knows no children yet.
  const first = useChildren([])
  const second = useChildren(nestedTiles(entries, first, depth, { box: BOX, weight }).looked)
  const third = useChildren(nestedTiles(entries, second, depth, { box: BOX, weight }).looked)
  return nestedTiles(entries, third, depth, { box: BOX, weight }).tiles
}

function filesText(files: number): string {
  return `${formatCount(files)} ${files === 1 ? 'file' : 'files'}`
}

function lastWrite(newest: number | null | undefined): string {
  return newest == null
    ? 'no known write'
    : `last write ${new Date(newest * 1000).toISOString().slice(0, 10)}`
}

/**
 * The box, the tooltip, and the label of a tile. A tile without a level inside it draws the
 * hatch over its cleanable share, at the bottom; a tile with a level inside leaves it to them.
 */
function TileShape({ tile, mode, active }: { tile: Tile; mode: TreemapMode; active: boolean }) {
  const { x, y, w, h, entry } = tile
  const share = tile.nested ? 0 : cleanableShare(tile)
  const fill = tileColor(tile, mode.color)
  return (
    <>
      <title>
        {`${entry.name}: ${formatBytes(entry.size)}, ${entry.cleanable_bytes > 0 ? formatBytes(entry.cleanable_bytes) : 'nothing'} cleanable, ${filesText(entry.files)}, ${lastWrite(entry.newest_mtime)}`}
      </title>
      <rect
        x={x}
        y={y}
        width={w}
        height={h}
        rx={3}
        style={{ fill }}
        className={`group-focus-visible:stroke-foreground group-focus-visible:stroke-4 ${
          active ? 'stroke-foreground stroke-2' : 'stroke-card stroke-2'
        }`}
      />
      {share > 0 && (
        <rect
          x={x}
          y={y + h * (1 - share)}
          width={w}
          height={h * share}
          rx={3}
          fill={`url(#${HATCH_ID})`}
          className="pointer-events-none"
        />
      )}
      <TileLabel tile={tile} area={mode.area} halo={fill} />
    </>
  )
}

/** The name and the measure of a tile, with a halo of the tile color that keeps them clear of the hatch. */
function TileLabel({ tile, area, halo }: { tile: Tile; area: TreemapMode['area']; halo: string }) {
  const style = {
    stroke: halo,
    strokeWidth: 4,
    strokeLinejoin: 'round',
    paintOrder: 'stroke',
  } as const
  const { x, y, w, h, entry } = tile
  const size = area === 'files' ? filesText(entry.files) : formatBytes(entry.size)
  if (tile.nested) {
    return w > LABEL_MIN_W ? (
      <text
        x={x + 6}
        y={y + HEAD_H - 5}
        className="pointer-events-none fill-card text-xs"
        style={style}
      >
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
      <text x={x + 8} y={y + 18} className="pointer-events-none fill-card text-xs" style={style}>
        {clip(entry.name, w)}
      </text>
      <text
        x={x + 8}
        y={y + 34}
        className="pointer-events-none fill-card font-mono text-[11px]"
        style={style}
      >
        {size}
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
  mode,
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
  mode: TreemapMode
  depth: number
  activeNode: number | null
  focusNode: number | null
  onFocused: () => void
  onOpen: (entry: TreeEntry) => void
  onEnter: (entry: TreeEntry) => void
  onUp: () => void
  onMenu: (entry: TreeEntry, anchor: MenuAnchor) => void
}) {
  const tiles = useTiles(entries, depth, weightOf(mode.area))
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
      <defs>
        <pattern
          id={HATCH_ID}
          width={6}
          height={6}
          patternUnits="userSpaceOnUse"
          patternTransform="rotate(45)"
        >
          <line x1={0} y1={0} x2={0} y2={6} className="stroke-hatch" strokeWidth={2} />
        </pattern>
      </defs>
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
            <TileShape tile={tile} mode={mode} active={entry.node === activeNode} />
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
