import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

export const historyQuery = queryOptions({ queryKey: ['history'], queryFn: () => api.history() })

export const configQuery = queryOptions({ queryKey: ['config'], queryFn: () => api.getConfig() })
