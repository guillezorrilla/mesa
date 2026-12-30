import type { ApiMonitorRun } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { type AutomationDraft, MAX_ROWS, newExample } from './draft';

type Missed = Pick<AutomationDraft['examples'][number], 'method' | 'path'> & {
  /** The monitor's own request, which its mock route answers, not an example. */
  action: 'check' | 'example' | 'unsupported';
  count: number;
};

/** What reached a mock with nothing to answer it, newest run first. */
function missedIn(history: ApiMonitorRun[]) {
  const found = new Map<string, Missed>();
  const add = (method: Missed['method'], path: string, action: Missed['action']) => {
    const key = `${action} ${method} ${path}`;
    const last = found.get(key);
    found.set(key, { method, path, action, count: (last?.count ?? 0) + 1 });
  };
  for (const run of history) {
    for (const attempt of run.attempts) if (attempt.status === 404) add('GET', run.route, 'check');
    for (const step of run.steps ?? [])
      if (step.unmatched)
        add(step.method, step.path, step.canAddExample ? 'example' : 'unsupported');
  }
  return [...found];
}

/** The unmatched requests of the kept runs, each with the change that would answer it. */
export function UnmatchedTraffic({
  history,
  values,
  edit,
  disabled,
}: {
  history: ApiMonitorRun[];
  values: AutomationDraft;
  edit: (values: AutomationDraft) => void;
  disabled: boolean;
}) {
  const { route, flow, examples } = values;
  const missed = missedIn(history);
  const needsFix = ({ action, method, path }: Missed) =>
    action === 'check'
      ? route === path && route !== flow.endpoint
      : !examples.some((each) => each.method === method && each.path === path);
  return (
    <section aria-label="Unmatched traffic" className="grid gap-2 border-t pt-3">
      <strong className="font-medium">Unmatched traffic</strong>
      {missed.length ? (
        <ul className="grid gap-1">
          {missed.map(([key, each]) => (
            <li key={key} className="flex min-h-8 flex-wrap items-center gap-3">
              <code className="min-w-0 grow basis-24 wrap-anywhere">
                {each.method} {each.path}
              </code>
              {each.action === 'unsupported' ? (
                <span className="text-muted-foreground">
                  This path cannot be saved as an example.
                </span>
              ) : (
                needsFix(each) && (
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={
                      disabled || (each.action === 'example' && examples.length >= MAX_ROWS)
                    }
                    aria-label={
                      each.action === 'check'
                        ? `Request ${flow.endpoint} instead of ${each.path}`
                        : `Add example for ${each.method} ${each.path}`
                    }
                    onClick={() =>
                      edit(
                        each.action === 'check'
                          ? { ...values, route: flow.endpoint }
                          : {
                              ...values,
                              examples: [
                                ...examples,
                                newExample({ method: each.method, path: each.path }),
                              ],
                            },
                      )
                    }
                  >
                    {each.action === 'check' ? `Request ${flow.endpoint}` : 'Add example'}
                  </Button>
                )
              )}
              <span className="shrink-0 text-muted-foreground tabular-nums">{each.count}</span>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-muted-foreground">No unmatched requests in the kept runs.</p>
      )}
    </section>
  );
}
