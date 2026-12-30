import type { ApiCheck, ApiOutcome, ApiResponse, ApiSuggestion } from '@mesa/core/browser';
import { ListChecks, Play, Plus, Sparkles } from 'lucide-react';
import { useState, useTransition } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { useCall } from '@/lib/calls/useCommand';
import { CheckRow } from './checks/CheckRow';
import { checkOf, keyOf, maxChecks, problemOf } from './checks/check';
import { SuggestDialog } from './checks/SuggestDialog';

type Props = {
  checks: ApiCheck[];
  change: (checks: ApiCheck[]) => void;
  ask?: () => void;
  response?: ApiResponse;
  /** The checks that the response's outcomes answer, in their order. */
  checked?: ApiCheck[];
  onRechecked?: (response: ApiResponse, checked: ApiCheck[], outcomes: ApiOutcome[]) => void;
};

function useChecks({ checks, response, onRechecked }: Props) {
  const call = useCall();
  const [error, setError] = useState('');
  const [suggestions, setSuggestions] = useState<ApiSuggestion[]>();
  const [pending, start] = useTransition();
  const ask = (then: 'run' | 'suggest') => {
    if (!response) return;
    start(async () => {
      const result = await call('api.check', { checks, response });
      if (!result.ok) return setError(result.error.message);
      setError('');
      if (then === 'run') onRechecked?.(response, checks, result.data.outcomes);
      else setSuggestions(result.data.suggestions);
    });
  };
  return { error, pending, ask, suggestions, close: () => setSuggestions(undefined) };
}

export function TestsPanel(props: Props) {
  const { checks, change, response, checked = [] } = props;
  const { error, pending, ask, suggestions, close } = useChecks(props);
  const invalid = checks.some(problemOf);
  // Matched by content, so a result stays with its test when others are added, edited or removed.
  const outcomes = new Map(checked.map((c, i) => [keyOf(c), response?.outcomes?.[i]]));
  const ran = checks.flatMap((c) => outcomes.get(keyOf(c)) ?? []);
  const room = maxChecks - checks.length;
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="mr-auto font-medium">Run on send</h3>
        <Button type="button" size="sm" variant="ghost" onClick={props.ask} disabled={!props.ask}>
          <Sparkles aria-hidden />
          Find project tests
        </Button>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={!response || pending || invalid || room <= 0}
          onClick={() => ask('suggest')}
        >
          <ListChecks aria-hidden />
          Suggest tests
        </Button>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={!props.onRechecked || !response || pending || invalid || !checks.length}
          onClick={() => ask('run')}
        >
          {pending ? <Spinner /> : <Play aria-hidden />}
          Run on response
        </Button>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={room <= 0}
          onClick={() => change([...checks, checkOf(checks.length ? 'jsonType' : 'status')])}
        >
          <Plus aria-hidden />
          Add test
        </Button>
      </div>
      <ErrorLine>{error}</ErrorLine>
      <p aria-live="polite" className="text-muted-foreground text-xs">
        {!checks.length
          ? 'Check the status, a header, the response time or a JSON field. Send the request once to get suggestions from its response.'
          : !response
            ? 'Send the request to run these tests.'
            : ran.length
              ? `${ran.filter((o) => o.passed).length} of ${ran.length} passed on this response, HTTP ${response.status}.${ran.length < checks.length ? ` ${checks.length - ran.length} not run yet.` : ''}`
              : 'Run these tests on this response without sending the request again.'}
      </p>
      {checks.length > 0 && (
        <ul className="divide-y rounded-lg border bg-background">
          {checks.map((check, i) => (
            <CheckRow
              // biome-ignore lint/suspicious/noArrayIndexKey: Editable tests may be identical.
              key={i}
              check={check}
              n={i + 1}
              outcome={outcomes.get(keyOf(check))}
              change={(next) => change(checks.map((c, j) => (i === j ? next : c)))}
              remove={() => change(checks.filter((_, j) => i !== j))}
            />
          ))}
        </ul>
      )}
      {suggestions && response && (
        <SuggestDialog
          suggestions={suggestions}
          status={response.status}
          room={room}
          add={(picked) => {
            const keys = new Set(checks.map(keyOf));
            const added = [
              ...new Map(picked.map((check) => [keyOf(check), check])).values(),
            ].filter((check) => !keys.has(keyOf(check)));
            if (added.length) change([...checks, ...added]);
          }}
          close={close}
        />
      )}
    </div>
  );
}
