import type { ApiAsked, ApiTestReference } from '@mesa/core/browser';
import { TextLink } from '@/components/controls/TextLink';
import { CaseRow } from './CaseRow';

/** What tests the route has, by case. Nothing here runs a repository test. */
export function CoveragePanel({
  coverage,
  question,
  write,
  disabled,
  open,
}: {
  coverage: ApiAsked['coverage'];
  question: string;
  write: (value: string) => void;
  disabled: boolean;
  open: (path: string, line: number) => void;
}) {
  const link = ({ path, line }: ApiTestReference) => (
    <TextLink href={`${path}:${line}`} disabled={disabled} onOpen={() => open(path, line)}>
      {path}:{line}
    </TextLink>
  );
  const identity = ({ path, line, status, skipped }: ApiTestReference) =>
    JSON.stringify([path, line, status, !!skipped]);
  const shown = new Set(
    coverage?.cases.flatMap(({ test, skipped }) =>
      [test, skipped].flatMap((t) => (t ? [identity(t)] : [])),
    ),
  );
  const others = coverage?.matches.filter((match) => !shown.has(identity(match))) ?? [];
  return (
    <section aria-label="Project tests" className="grid gap-2 text-sm">
      <h3 className="font-medium">Project tests</h3>
      <p className="text-muted-foreground text-xs">
        {coverage?.matches.length
          ? 'Matched by method and route. No repository tests ran.'
          : coverage
            ? 'No matching route found. Coverage is unknown.'
            : 'Coverage unknown. Choose a project and attach a current request to find tests.'}
      </p>
      {!!coverage?.cases.length && (
        <ul className="divide-y rounded-lg border bg-panel">
          {coverage.cases.map((each) => (
            <CaseRow
              key={each.status}
              {...each}
              link={link}
              add={
                each.gap && !question.includes(each.gap)
                  ? () => write([question, each.gap].filter(Boolean).join('\n'))
                  : undefined
              }
              disabled={disabled}
            />
          ))}
        </ul>
      )}
      {others.length > 0 && (
        <div className="grid gap-1">
          <h4 className="font-medium">Other tests on this route</h4>
          <ul className="grid gap-1 [overflow-wrap:anywhere]">
            {others.map((match) => (
              <li key={identity(match)}>
                {link(match)}
                {match.status ? ` (HTTP ${match.status})` : ' (no status found)'}
                {match.skipped && ', skipped or expected to fail'}
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
