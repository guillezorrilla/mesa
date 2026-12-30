import type { ApiMonitorRun } from '@mesa/core/browser';
import { useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { StepLine } from '@/components/steps/StepLine';
import { NativeSelect } from '@/components/ui/native-select';

export function FlowPanel({ history }: { history: ApiMonitorRun[] }) {
  const [at, select] = useState<number>();
  const selected = history.find((item) => item.at === at);
  const run = selected ?? history[0];
  if (!run) return <CenteredState message="Start the monitor to inspect a run." />;
  return (
    <>
      <NativeSelect
        aria-label="Inspect run"
        value={selected ? history.indexOf(selected) : -1}
        onChange={(e) => select(history[Number(e.target.value)]?.at)}
      >
        <option value={-1}>Latest run</option>
        {history.map((item, i) => (
          <option key={item.at} value={i}>
            {new Date(item.at).toLocaleString()} / {item.passed ? 'Passed' : 'Failed'}
          </option>
        ))}
      </NativeSelect>
      <ul className="grid gap-4 rounded-md border bg-panel p-4">
        <StepLine
          state="done"
          title={`GET ${run.route}`}
          line={`This Mac / 127.0.0.1 / ok = ${run.example.ok}, failFirst = ${run.example.failFirst}, retries = ${run.retries}`}
        />
        {run.attempts.map((attempt, i) => (
          <StepLine
            key={i === 0 ? 'first' : `retry-${i}`}
            state={attempt.passed ? 'done' : 'failed'}
            title={
              (i ? `Retry ${i}` : 'Check') +
              ' / ' +
              (attempt.status ? `HTTP ${attempt.status}` : 'No response')
            }
            line={
              attempt.status === 404
                ? 'Unmatched route. No retry.'
                : attempt.ok === null
                  ? 'Loopback request failed.'
                  : `Response /ok = ${String(attempt.ok)}. Expected HTTP 200 and true.`
            }
          />
        ))}
        <StepLine
          state={run.passed ? 'done' : 'failed'}
          title={run.passed ? 'Passed' : 'Failed'}
          line={
            run.notification
              ? `Local notification recorded / ${run.notification}`
              : 'No change in health.'
          }
        />
      </ul>
    </>
  );
}
