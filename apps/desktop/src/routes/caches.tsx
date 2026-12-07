import { createFileRoute } from '@tanstack/react-router'

import { Caches } from '@/features/caches/Caches'

export const Route = createFileRoute('/caches')({ component: Caches })
