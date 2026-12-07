import { Link } from '@tanstack/react-router'

import { PathText, RuleCell } from '@/components/data'

const LINK = 'rounded-sm underline-offset-4 hover:underline focus-visible:outline-2'

/** A project, linked to its candidates in Cleanup. */
export function ProjectLink({ project }: { project: string }) {
  return (
    <Link
      to="/cleanup"
      search={{ project }}
      className={LINK}
      title="Show its candidates in Cleanup"
    >
      <PathText path={project} />
    </Link>
  )
}

/** An ecosystem, linked to its candidates in Cleanup. The Trash has no candidates. */
export function EcosystemLink({ ecosystem }: { ecosystem: string }) {
  if (ecosystem === 'trash') {
    return <RuleCell ecosystem={ecosystem}>Trash</RuleCell>
  }
  return (
    <Link
      to="/cleanup"
      search={{ ecosystem }}
      className={LINK}
      title="Show its candidates in Cleanup"
    >
      <RuleCell ecosystem={ecosystem} />
    </Link>
  )
}

/** A rule, linked to its definition in Rules and to its failed cleanups in History. */
export function RuleLinks({ ruleId }: { ruleId: string }) {
  return (
    <span className="inline-flex flex-wrap items-baseline gap-x-3">
      <Link to="/rules" search={{ q: ruleId }} className={LINK} title="Show the rule">
        <code>{ruleId}</code>
      </Link>
      <Link
        to="/history"
        search={{ q: ruleId, failed: true }}
        className={`${LINK} text-xs text-muted-foreground`}
      >
        Failed cleanups
      </Link>
    </span>
  )
}
