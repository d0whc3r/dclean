import type { Alert } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { PathText } from '@/components/data'
import { ecoName } from '@/lib/ecosystems'
import { formatBytes } from '@/lib/format'

const LINK = 'text-foreground/80 underline decoration-input hover:text-primary'

/** The growth alerts of the last scan. It only reports: each line links to the view that shows what grew. */
export function AlertBanner({ alerts }: { alerts: Alert[] | undefined }) {
  if (alerts === undefined || alerts.length === 0) {
    return null
  }
  return (
    <Card className="col-span-full grid gap-2 border-primary p-4" role="status">
      <h2 className="font-medium">Growth alerts</h2>
      <ul className="m-0 grid list-none gap-1 p-0 text-sm">
        {alerts.map((alert) => (
          <li key={alert.rule_id}>
            <span className="font-medium">{alert.rule_id}</span>: <Scope alert={alert} /> grew from{' '}
            <span className="measured">{formatBytes(alert.baseline)}</span> to{' '}
            <span className="measured">{formatBytes(alert.current)}</span>
            <span className="text-muted-foreground">, threshold {threshold(alert)}.</span>{' '}
            <Review alert={alert} />
          </li>
        ))}
      </ul>
    </Card>
  )
}

function Scope({ alert }: { alert: Alert }) {
  switch (alert.scope) {
    case 'ecosystem': {
      return <>the {ecoName(alert.key ?? null)} artifacts</>
    }
    case 'project': {
      return (
        <>
          the project <PathText path={alert.key ?? ''} />
        </>
      )
    }
    case 'cleanable': {
      return <>the cleanable space</>
    }
    case 'total': {
      return <>the scanned folder</>
    }
  }
}

function Review({ alert }: { alert: Alert }) {
  const key = alert.key ?? undefined
  switch (alert.scope) {
    case 'ecosystem': {
      return (
        <Link to="/cleanup" search={{ ecosystem: key }} className={LINK}>
          Review the candidates
        </Link>
      )
    }
    case 'project': {
      return (
        <Link to="/cleanup" search={{ project: key }} className={LINK}>
          Review the candidates
        </Link>
      )
    }
    case 'cleanable':
    case 'total': {
      return (
        <Link to="/analysis" className={LINK}>
          Compare the scans
        </Link>
      )
    }
  }
}

function threshold(alert: Alert): string {
  const parts = [
    alert.growth_bytes == null ? null : `+${formatBytes(alert.growth_bytes)}`,
    alert.growth_percent == null ? null : `+${alert.growth_percent}%`,
  ]
  return parts.filter((p) => p !== null).join(' or ')
}
