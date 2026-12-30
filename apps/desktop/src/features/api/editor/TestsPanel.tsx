import type { ApiCheck, ApiOutcome, ApiResponse } from '@mesa/core/browser';
import { Play, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { CheckList } from './checks/CheckList';
import { keyOf, maxChecks, problemOf } from './checks/check';
import { RepositoryTests } from './checks/RepositoryTests';
import { SuggestDialog } from './checks/SuggestDialog';
import { type Contract, useChecks } from './checks/useChecks';
import { type Repository, useRepositoryTests } from './checks/useRepositoryTests';

type Props = {
  checks: ApiCheck[];
  change: (checks: ApiCheck[]) => void;
  repository?: Repository;
  response?: ApiResponse;
  stale?: boolean;
  contract?: Contract;
  /** The checks that the response's outcomes answer, in their order. */
  checked?: ApiCheck[];
  onRechecked?: (response: ApiResponse, checked: ApiCheck[], outcomes: ApiOutcome[]) => void;
};

export function TestsPanel(props: Props) {
  const { checks, change, response, checked = [] } = props;
  const { error, running, suggesting, run, suggest, suggestions, note, close } = useChecks(props);
  const [tab, setTab] = useState<'checks' | 'repository'>('checks');
  const scan = useRepositoryTests(props.repository, props.stale ? undefined : response);
  const count = scan?.result?.coverage?.matches.length;
  const pending = running || suggesting;
  const invalid = checks.some(problemOf);
  // Consume each result once, even when a new row duplicates an executed check.
  const remaining = checked.map((check, i) => ({
    key: keyOf(check),
    outcome: response?.outcomes?.[i],
  }));
  const outcomes = checks.map((check) => {
    const key = keyOf(check);
    const index = remaining.findIndex((row) => row.key === key);
    return index < 0 ? undefined : remaining.splice(index, 1)[0]?.outcome;
  });
  const ran = outcomes.filter((outcome) => outcome !== undefined);
  const room = maxChecks - checks.length;
  return (
    <div className="@container space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <TabLine
          label="Tests"
          look="pill"
          className="mr-auto [&_button]:text-[13px]"
          value={tab}
          onChange={setTab}
          tabs={[
            ['checks', checks.length ? `Request checks (${checks.length})` : 'Request checks'],
            ['repository', count === undefined ? 'Repository' : `Repository (${count})`],
          ]}
        />
        {tab === 'checks' && (
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              size="sm"
              variant="ghost"
              className="text-state-working hover:text-state-working"
              disabled={!response || props.stale || pending || invalid || room <= 0}
              onClick={suggest}
            >
              {suggesting ? <Spinner /> : <Sparkles aria-hidden />}
              Generate tests
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={!props.onRechecked || !response || pending || invalid || !checks.length}
              onClick={run}
            >
              {running ? <Spinner /> : <Play aria-hidden />}
              Run on response
            </Button>
          </div>
        )}
      </div>
      {tab === 'repository' ? (
        <div role="tabpanel" aria-label="Repository">
          <RepositoryTests scan={scan} />
        </div>
      ) : (
        <div role="tabpanel" aria-label="Request checks" className="space-y-3">
          <ErrorLine>{error}</ErrorLine>
          <CheckList checks={checks} outcomes={outcomes} change={change} />
          <p aria-live="polite" className="text-muted-foreground text-xs">
            {!checks.length
              ? 'Checks run each time you send. Send the request once to generate tests from its response.'
              : !response
                ? 'Send the request to run these checks.'
                : ran.length
                  ? `${ran.filter((o) => o.passed).length} of ${ran.length} passed on this response, HTTP ${response.status}.${ran.length < checks.length ? ` ${checks.length - ran.length} not run yet.` : ''}`
                  : 'Run these checks on this response without sending the request again.'}
          </p>
          {props.stale && response && (
            <p className="text-muted-foreground text-xs">
              This response predates your edits. You can recheck it or send the current draft for
              new suggestions.
            </p>
          )}
        </div>
      )}
      {tab === 'checks' && suggestions && response && !props.stale && (
        <SuggestDialog
          suggestions={suggestions}
          status={response.status}
          note={note}
          checks={checks}
          add={(picked) => change([...checks, ...picked])}
          close={close}
        />
      )}
    </div>
  );
}
