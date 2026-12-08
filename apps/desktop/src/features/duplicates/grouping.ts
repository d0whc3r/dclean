import type { DuplicateGroup } from '@dclean/api'

import { splitPath } from '@/lib/format'

export type Category = 'media' | 'archives' | 'documents' | 'code' | 'build' | 'other'

export const CATEGORY_LABEL: Record<Category, string> = {
  media: 'Media',
  archives: 'Archives',
  documents: 'Documents',
  code: 'Code',
  build: 'Build output',
  other: 'Other',
}

/** The category of each file extension, in lower case. An extension not listed is `other`. */
const EXTENSIONS: Record<Exclude<Category, 'other'>, readonly string[]> = {
  media: [
    'jpg',
    'jpeg',
    'png',
    'gif',
    'webp',
    'heic',
    'tif',
    'tiff',
    'bmp',
    'svg',
    'raw',
    'cr2',
    'nef',
    'mp3',
    'wav',
    'flac',
    'aac',
    'm4a',
    'ogg',
    'mp4',
    'mov',
    'mkv',
    'avi',
    'webm',
    'm4v',
  ],
  archives: [
    'zip',
    'tar',
    'gz',
    'tgz',
    'bz2',
    'xz',
    'zst',
    '7z',
    'rar',
    'dmg',
    'iso',
    'pkg',
    'deb',
    'rpm',
  ],
  documents: [
    'pdf',
    'doc',
    'docx',
    'xls',
    'xlsx',
    'ppt',
    'pptx',
    'odt',
    'ods',
    'odp',
    'rtf',
    'txt',
    'md',
    'csv',
    'epub',
    'pages',
    'numbers',
    'key',
  ],
  code: [
    'js',
    'mjs',
    'cjs',
    'ts',
    'tsx',
    'jsx',
    'json',
    'rs',
    'go',
    'py',
    'rb',
    'java',
    'kt',
    'swift',
    'c',
    'h',
    'cc',
    'cpp',
    'hpp',
    'cs',
    'php',
    'sh',
    'toml',
    'yaml',
    'yml',
    'html',
    'css',
    'scss',
    'map',
  ],
  build: [
    'o',
    'a',
    'so',
    'dylib',
    'dll',
    'exe',
    'class',
    'jar',
    'war',
    'pyc',
    'wasm',
    'rlib',
    'rmeta',
    'obj',
    'lib',
    'node',
    'whl',
    'gem',
  ],
}

const CATEGORY_OF = new Map<string, Category>(
  Object.entries(EXTENSIONS).flatMap(([category, list]) =>
    // The keys of EXTENSIONS are categories.
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion
    list.map((ext) => [ext, category as Category] as const),
  ),
)

function extension(path: string): string {
  const { name } = splitPath(path)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

/** The category of the extension of the first copy: the copies have the same content. */
export function categoryOf(group: DuplicateGroup): Category {
  return CATEGORY_OF.get(extension(group.files[0]?.path ?? '')) ?? 'other'
}

/** The bytes that moving all copies but one frees. */
export function reclaimable(group: DuplicateGroup): number {
  return group.len * (group.files.length - 1)
}

export type GroupBy = 'none' | 'folder' | 'category' | 'size' | 'age'

export const GROUP_BY_OPTIONS: readonly { value: GroupBy; label: string }[] = [
  { value: 'none', label: 'No grouping' },
  { value: 'folder', label: 'Folder' },
  { value: 'category', label: 'Category' },
  { value: 'size', label: 'Size range' },
  { value: 'age', label: 'Age' },
]

/** The folder that holds every copy of the group. */
export function commonFolder(group: DuplicateGroup): string {
  const dirs = group.files.map((f) => f.path.split('/').slice(0, -1))
  const first = dirs[0] ?? []
  let n = 0
  while (n < first.length && dirs.every((d) => d[n] === first[n])) {
    n += 1
  }
  return first.slice(0, n).join('/') || '/'
}

const MIB = 1024 * 1024
const SIZE_RANGES: readonly [number, string][] = [
  [MIB, 'Under 1 MiB'],
  [10 * MIB, '1 to 10 MiB'],
  [100 * MIB, '10 to 100 MiB'],
  [1024 * MIB, '100 MiB to 1 GiB'],
  [Infinity, '1 GiB and more'],
]

const DAY = 86_400
const AGES: readonly [number, string][] = [
  [30 * DAY, 'Changed in the last 30 days'],
  [365 * DAY, 'Changed in the last year'],
  [Infinity, 'Older than a year'],
]

function bucket(ranges: readonly [number, string][], value: number): string {
  return ranges.find(([limit]) => value < limit)?.[1] ?? ''
}

function keyOf(group: DuplicateGroup, by: GroupBy, nowSecs: number): string {
  switch (by) {
    case 'none':
      return ''
    case 'folder':
      return commonFolder(group)
    case 'category':
      return CATEGORY_LABEL[categoryOf(group)]
    case 'size':
      return bucket(SIZE_RANGES, group.len)
    case 'age':
      // The newest copy says when the content last arrived.
      return bucket(AGES, nowSecs - Math.max(...group.files.map((f) => f.modified_secs)))
  }
}

export interface Section {
  label: string
  /** The reclaimable bytes and the number of all the groups of the section. */
  reclaimable: number
  count: number
  /** The groups of the section among the first `limit` of the list. */
  groups: DuplicateGroup[]
}

/**
 * The groups in sections by `by`, the most reclaimable section first; with `none`, one section.
 * Each section counts all its groups but keeps only those among the first `limit`, and a section
 * that keeps none is dropped.
 */
export function sections(
  groups: readonly DuplicateGroup[],
  by: GroupBy,
  nowSecs: number,
  limit = Infinity,
): Section[] {
  const map = new Map<string, Section>()
  for (const [index, group] of groups.entries()) {
    const label = keyOf(group, by, nowSecs)
    const section = map.get(label) ?? { label, reclaimable: 0, count: 0, groups: [] }
    section.reclaimable += reclaimable(group)
    section.count += 1
    if (index < limit) {
      section.groups.push(group)
    }
    map.set(label, section)
  }
  return [...map.values()]
    .filter((section) => section.groups.length > 0)
    .toSorted((a, b) => b.reclaimable - a.reclaimable)
}
