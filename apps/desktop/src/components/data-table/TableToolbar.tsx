import { InputGroup, InputGroupAddon, InputGroupInput } from '@dclean/ui/components/input-group'
import type { RowData } from '@tanstack/react-table'
import { Search } from 'lucide-react'

import { ColumnsMenu } from './ColumnsMenu'
import type { DataTableModel } from './useDataTable'

/** The search of a table, which sets its global filter, and its column menu. */
export function TableToolbar<T extends RowData>({
  model,
  label,
}: {
  model: DataTableModel<T>
  /** The name and placeholder of the search, such as `Filter by path`. */
  label: string
}) {
  'use no memo'
  const { table } = model
  return (
    <div className="flex flex-wrap items-center gap-3">
      <InputGroup className="w-72 max-md:w-full">
        <InputGroupAddon>
          <Search aria-hidden="true" />
        </InputGroupAddon>
        <InputGroupInput
          type="search"
          value={typeof table.state.globalFilter === 'string' ? table.state.globalFilter : ''}
          onChange={(event) => table.setGlobalFilter(event.target.value)}
          placeholder={label}
          aria-label={label}
          autoComplete="off"
        />
      </InputGroup>
      <div className="ms-auto">
        <ColumnsMenu model={model} />
      </div>
    </div>
  )
}
