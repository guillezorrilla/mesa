import type { ApiMonitorRun } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import type { AutomationDraft } from './draft';
import { ExampleRows } from './ExampleRows';

/** What reached a mock with no example for it, newest run first. */
const unmatchedOf = (history: ApiMonitorRun[]) =>
  history.flatMap((run) => [
    ...run.attempts.filter((a) => a.status === 404).map(() => `GET ${run.route}`),
    ...(run.steps ?? []).filter((s) => s.unmatched).map((s) => `${s.method} ${s.path}`),
  ]);

export function MockPanel({
  values,
  edit,
  history,
  pending,
}: {
  values: AutomationDraft;
  edit: (value: AutomationDraft) => void;
  history: ApiMonitorRun[];
  pending: boolean;
}) {
  const missed = unmatchedOf(history);
  const counts = [...new Set(missed)].map(
    (name) => [name, missed.filter((each) => each === name).length] as const,
  );
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        Mock route
        <SegmentedControl
          label="Mock route"
          value={values.flow.endpoint}
          disabled={pending}
          options={[
            ['/health', '/health'],
            ['/ready', '/ready'],
          ]}
          onChange={(endpoint) => edit({ ...values, flow: { ...values.flow, endpoint } })}
        />
      </div>
      <Label className="grid gap-1">
        Monitor request
        <NativeSelect
          disabled={pending}
          value={values.route}
          onChange={(e) =>
            edit({
              ...values,
              route:
                e.target.value === '/missing'
                  ? '/missing'
                  : e.target.value === '/ready'
                    ? '/ready'
                    : '/health',
            })
          }
        >
          <option value="/health">GET /health</option>
          <option value="/ready">GET /ready</option>
          <option value="/missing">GET /missing (unmatched)</option>
        </NativeSelect>
      </Label>
      <Label className="grid gap-2">
        Mock example
        <Textarea
          disabled={pending}
          value={values.example}
          className="min-h-32 font-mono"
          spellCheck={false}
          onChange={(e) => edit({ ...values, example: e.target.value })}
        />
      </Label>
      <p className="text-muted-foreground">
        Set ok to true for HTTP 200 or false for 503. To test retries, set failFirst to 1 or 2. All
        other fields are discarded.
      </p>
      <ExampleRows
        examples={values.examples}
        disabled={pending}
        edit={(examples) => edit({ ...values, examples })}
      />
      <section aria-label="Unmatched traffic" className="grid gap-2 border-t pt-3">
        <strong className="font-medium">Unmatched traffic</strong>
        {counts.length ? (
          <ul className="grid gap-1">
            {counts.map(([name, count]) => (
              <li key={name} className="flex justify-between gap-3">
                <code className="min-w-0 break-words">{name}</code>
                <span className="shrink-0 text-muted-foreground tabular-nums">{count}</span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-muted-foreground">No unmatched requests in the kept runs.</p>
        )}
      </section>
    </>
  );
}
