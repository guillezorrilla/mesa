import type { ApiAutomation, ApiAutomationAction, ApiMonitorRun } from '@mesa/core/browser';
import { useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { StepLine } from '@/components/steps/StepLine';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

const keyOf = (run: ApiMonitorRun) => run.id ?? run.at;
const outcome = (run: ApiMonitorRun) =>
  run.cancelled ? 'Cancelled' : run.passed ? 'Passed' : 'Failed';

export function FlowPanel({
  history,
  diagnosis,
  pending,
  send,
}: {
  history: ApiMonitorRun[];
  diagnosis: ApiAutomation['diagnosis'];
  pending: boolean;
  send: (action: ApiAutomationAction) => void;
}) {
  const [key, select] = useState<number | string>();
  const selected = history.find((item) => keyOf(item) === key);
  const run = selected ?? history[0];
  if (!run) return <CenteredState message="Start the monitor to inspect a run." />;
  const id = run.id;
  return (
    <>
      <NativeSelect
        aria-label="Inspect run"
        value={selected ? history.indexOf(selected) : -1}
        onChange={(e) => {
          const picked = history[Number(e.target.value)];
          select(picked && keyOf(picked));
        }}
      >
        <option value={-1}>Latest run</option>
        {history.map((item, i) => (
          <option key={keyOf(item)} value={i}>
            {new Date(item.at).toLocaleString()} / {outcome(item)}
          </option>
        ))}
      </NativeSelect>
      <ul className="grid gap-4 rounded-md border bg-panel p-4">
        <StepLine
          state="done"
          title={`GET ${run.route}`}
          line={`This Mac / 127.0.0.1 / mock ${run.flow.endpoint} / ok = ${run.example.ok}, failFirst = ${run.example.failFirst}, retries = ${run.retries}`}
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
        {run.branch && (
          <StepLine
            state="done"
            title={`${run.flow.map === 'ok' ? 'Response /ok' : 'Needed a retry'} = ${run.mapped}`}
            line={`Branch / ${run.branch}`}
          />
        )}
        {run.verification && (
          <StepLine
            state={run.verification.passed ? 'done' : 'failed'}
            title="POST /verify"
            line={`Sent ok = ${run.mapped} / ${run.verification.status ? `HTTP ${run.verification.status}` : 'No response'}`}
          />
        )}
        <StepLine
          state={run.cancelled ? 'todo' : run.passed ? 'done' : 'failed'}
          title={outcome(run)}
          line={
            run.notification
              ? `Local notification recorded / ${run.notification}`
              : 'No change in health.'
          }
        />
      </ul>
      {id && !run.passed && !run.cancelled && (
        <div className="grid gap-2 border-t pt-3">
          <p>Ask Codex which part to check first. Only these values go to your Codex provider.</p>
          <code className="break-words text-xs">
            HTTP {run.attempts.map((a) => a.status ?? 'none').join(', ')} / mapped{' '}
            {String(run.mapped)} / branch {run.branch ?? 'none'} / verification{' '}
            {run.verification?.status ?? 'none'}
          </code>
          <Button
            size="sm"
            variant="outline"
            className="justify-self-start"
            disabled={pending}
            onClick={() =>
              send({ action: 'diagnose', id, approved: true, runId: crypto.randomUUID() })
            }
          >
            Approve Codex diagnosis
          </Button>
          {diagnosis?.id === id && <p role="status">Codex / {diagnosis.output}</p>}
        </div>
      )}
    </>
  );
}
