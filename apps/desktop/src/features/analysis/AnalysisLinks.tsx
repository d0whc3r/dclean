import { Link } from '@tanstack/react-router'

import { PathText, RuleCell } from '@/components/data'

import type { RuleSpace } from './chart-data'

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

/** A rule, linked to its definition in Rules. */
export function RuleLink({ ruleId }: { ruleId: string }) {
  return (
    <Link to="/rules" search={{ q: ruleId }} className={LINK} title="Show the rule">
      <code>{ruleId}</code>
    </Link>
  )
}

/** A rule, linked to its definition in Rules and to its failed cleanups in History. */
export function RuleLinks({ ruleId }: { ruleId: string }) {
  return (
    <span className="inline-flex flex-wrap items-baseline gap-x-3">
      <RuleLink ruleId={ruleId} />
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

/** A rule of the space chart, linked to the view that lists its items: Tool caches or Cleanup. */
export function SpaceRuleLink({ rule }: { rule: RuleSpace }) {
  const name = <RuleCell ecosystem={rule.ecosystem}>{rule.name}</RuleCell>
  if (rule.cache) {
    return (
      <Link
        to="/caches"
        search={{ rule: rule.key }}
        className={LINK}
        title="Show it in Tool caches"
      >
        {name}
      </Link>
    )
  }
  return (
    <Link
      to="/cleanup"
      search={{ rule: rule.key, safety: rule.safety }}
      className={LINK}
      title="Show its candidates in Cleanup"
    >
      {name}
    </Link>
  )
}
