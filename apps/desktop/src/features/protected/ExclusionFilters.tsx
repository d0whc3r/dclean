import { Segmented } from '@dclean/ui/patterns/segmented'

import { FilterBar, FilterItem } from '@/components/filters/FilterBar'

import { type KindFilter, type StateFilter, STATE_LABEL } from './exclusions'

/** The filters of the saved paths: the path text, the kind, and the state. */
export function ExclusionFilters({
  query,
  kind,
  state,
  shown,
  onQuery,
  onKind,
  onState,
}: {
  query: string
  kind: KindFilter
  state: StateFilter
  shown: number
  onQuery: (query: string) => void
  onKind: (kind: KindFilter) => void
  onState: (state: StateFilter) => void
}) {
  return (
    <FilterBar
      label="Filter by path"
      query={query}
      onQuery={onQuery}
      active={kind !== 'all' || state !== 'all'}
      onClearAll={() => {
        onKind('all')
        onState('all')
      }}
      shown={shown}
    >
      <FilterItem label="Kind" active={kind !== 'all'} onClear={() => onKind('all')}>
        <Segmented
          label="Kind filter"
          className="pe-7"
          value={kind}
          options={[
            { value: 'all', label: 'All kinds' },
            { value: 'protect', label: 'Protected' },
            { value: 'ignore', label: 'Ignored' },
          ]}
          onValueChange={onKind}
        />
      </FilterItem>
      <FilterItem label="State" active={state !== 'all'} onClear={() => onState('all')}>
        <Segmented
          label="State filter"
          className="pe-7"
          value={state}
          options={[
            { value: 'all', label: 'All states' },
            { value: 'present', label: STATE_LABEL.present },
            { value: 'missing', label: STATE_LABEL.missing },
            { value: 'unmounted', label: 'Not mounted' },
          ]}
          onValueChange={onState}
        />
      </FilterItem>
    </FilterBar>
  )
}
