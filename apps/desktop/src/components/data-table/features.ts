import {
  aggregationFn_sum,
  columnFacetingFeature,
  columnFilteringFeature,
  columnGroupingFeature,
  columnOrderingFeature,
  columnPinningFeature,
  columnResizingFeature,
  columnSizingFeature,
  columnVisibilityFeature,
  createFacetedRowModel,
  createExpandedRowModel,
  createFacetedUniqueValues,
  createFilteredRowModel,
  createGroupedRowModel,
  createSortedRowModel,
  filterFn_includesString,
  globalFilteringFeature,
  rowAggregationFeature,
  rowExpandingFeature,
  rowSelectionFeature,
  rowSortingFeature,
  sortFn_basic,
  sortFn_text,
  tableFeatures,
  type ColumnDef,
  type RowData,
} from '@tanstack/react-table'

/** The layout of a column, in `columnDef.meta`. */
export interface ColumnLayout {
  /** The plain name of the column, for the column menu and the resize handle. */
  label: string
  /** The classes of the header and of each cell. */
  className?: string
  /** A higher number hides first when the container is too narrow. A column without one never hides. */
  priority?: number
  /** The column takes the free width, and its size is its minimum. It does not resize. */
  grow?: boolean
  /**
   * A value that comes and goes, such as the state of a job. When the column folds, the value floats
   * over the end of the `grow` column instead of on a second line, so it never changes the height.
   */
  floats?: boolean
}

/** The TanStack Table features of every DataTable. */
export const features = tableFeatures({
  columnFilteringFeature,
  globalFilteringFeature,
  filteredRowModel: createFilteredRowModel(),
  filterFns: { includesString: filterFn_includesString },
  columnFacetingFeature,
  facetedRowModel: createFacetedRowModel(),
  facetedUniqueValues: createFacetedUniqueValues(),
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
  sortFns: { basic: sortFn_basic, text: sortFn_text },
  columnVisibilityFeature,
  columnOrderingFeature,
  columnPinningFeature,
  columnSizingFeature,
  columnResizingFeature,
  rowSelectionFeature,
  // A grouped table shows one header row for each group, with its rows below it while it is expanded.
  columnGroupingFeature,
  groupedRowModel: createGroupedRowModel(),
  rowAggregationFeature,
  aggregationFns: { sum: aggregationFn_sum },
  rowExpandingFeature,
  expandedRowModel: createExpandedRowModel(),
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- a type-only slot: TanStack ignores the value
  columnMeta: {} as ColumnLayout,
})

export type Features = typeof features

/** A column of a DataTable: a TanStack column definition with an id and a size in pixels. */
export type DataColumn<T extends RowData> = ColumnDef<Features, T> & {
  id: string
  size: number
  meta: ColumnLayout
}
