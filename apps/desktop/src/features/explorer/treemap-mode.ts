/** What the area of a treemap tile shows, and what its color shows. */
export interface TreemapMode {
  area: 'size' | 'files'
  color: 'eco' | 'age'
}

/** The steps of the age color, newest first: a tile whose newest write is less than `days` old. */
export const AGES = [
  { id: 'week', label: 'Last 7 days', days: 7 },
  { id: 'month', label: 'Last 30 days', days: 30 },
  { id: 'year', label: 'Last 12 months', days: 365 },
  { id: 'older', label: 'Older or unknown', days: Number.POSITIVE_INFINITY },
] as const
