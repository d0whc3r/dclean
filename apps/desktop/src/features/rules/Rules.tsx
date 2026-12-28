import { useQuery } from '@tanstack/react-query'
import { useNavigate, useSearch } from '@tanstack/react-router'

import { LinkedFilter } from '@/components/LinkedFilter'
import { ViewHead } from '@/components/ViewHead'
import { SectionPending } from '@/features/shell/NoScan'
import { useKeepKey } from '@/lib/scan-events'
import { throwWhenEmpty } from '@/lib/section-queries'

import { rulesQuery } from './queries'
import { RuleWorkspace } from './RuleWorkspace'
import { SafetyLevels } from './SafetyLevels'

/** The rules that say when a folder is a cache or a build artifact, and their editor. */
export function Rules() {
  const query = useQuery({ ...rulesQuery, throwOnError: throwWhenEmpty })
  const rules = query.data
  const keepKey = useKeepKey(query)
  const { q } = useSearch({ from: '/rules' })
  const navigate = useNavigate({ from: '/rules' })
  if (rules === undefined) {
    return <SectionPending label="Reading the rules" />
  }

  return (
    <section aria-labelledby="rules-h" className="grid content-start gap-4">
      <ViewHead id="rules-h" title="Rules">
        A rule says when a folder is a cache or a build artifact. A project rule needs a marker file
        beside the folder, so <span className="measured">target</span> counts only next to{' '}
        <span className="measured">Cargo.toml</span>.
      </ViewHead>
      <SafetyLevels rules={rules} />
      {q !== undefined && (
        <LinkedFilter onClear={() => void navigate({ search: {} })}>
          The rule <span className="measured">{q}</span> only.
        </LinkedFilter>
      )}
      {/* A new link opens the tab of its rule. */}
      <RuleWorkspace
        key={q}
        keepKey={keepKey}
        rules={q === undefined ? rules : rules.filter((rule) => rule.id === q)}
      />
      <p className="text-xs text-muted-foreground">
        Project rules come from kondo (MIT). Tool cache paths are not yet checked against each
        tool’s documentation.
      </p>
    </section>
  )
}
