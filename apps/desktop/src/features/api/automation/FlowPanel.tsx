import type { ApiAutomationAction, ApiMonitorRun } from '@mesa/core/browser';
import { useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { StepLine } from '@/components/steps/StepLine';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { DiagnosisPanel } from './DiagnosisPanel';
import { missedLine } from './missed';

const keyOf = (run: ApiMonitorRun) => run.id ?? run.at;
const outcome = (run: ApiMonitorRun) =>
  run.cancelled ? 'Cancelled' : run.passed ? 'Passed' : 'Failed';

type Step = NonNullable<ApiMonitorRun['steps']>[number];
/** A call that asked for another when it had none left. */
const spent = (step: Step, i: number, all: Step[]) =>
  step.branch === 'again' && i === all.length - 1;

export function FlowPanel({
  history,
  busy,
  pending,
  send,
  open,
}: {
  history: ApiMonitorRun[];
  /** A check is running, which adds to the history. */
  busy: boolean;
  pending: boolean;
  send: (action: ApiAutomationAction) => void;
  open: (tab: 'Monitor' | 'Mock' | 'Flow') => void;
}) {
  const [key, select] = useState<number | string>();
  const selected = history.find((item) => keyOf(item) === key);
  const run = selected ?? history[0];
  if (!run)
    return (
      <CenteredState
        title="No runs yet"
        message="Start the monitor to inspect a run."
        action={
          <Button variant="outline" size="sm" onClick={() => open('Monitor')}>
            Go to monitor
          </Button>
        }
      />
    );
  const id = run.id;
  return (
    <>
      <div className="flex items-center gap-2">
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
              {item.gap && ` / ${item.gap.runs} missed before`}
            </option>
          ))}
        </NativeSelect>
        <Button
          variant="outline"
          className="h-9 shrink-0"
          disabled={busy}
          onClick={() => send({ action: 'forget' })}
        >
          Clear history
        </Button>
      </div>
      <ul className="grid gap-4 rounded-md border bg-panel p-4">
        {run.gap && <StepLine state="todo" title="Missed checks" line={missedLine(run.gap)} />}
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
            line={`Branch / ${run.branch === 'steps' ? 'calls' : run.branch}`}
          />
        )}
        {run.steps?.map((step, i, all) => (
          <StepLine
            // biome-ignore lint/suspicious/noArrayIndexKey: a finished run's calls never move.
            key={i}
            state={
              step.branch && step.branch !== 'fail' && !spent(step, i, all) ? 'done' : 'failed'
            }
            title={`${step.method} ${step.path} / ${step.status ? `HTTP ${step.status}` : 'No response'}`}
            line={
              step.path.includes('{value}')
                ? `Not sent. Cannot use "${step.input}" in a path.`
                : step.unmatched
                  ? 'No mock example matches this call.'
                  : `Input ${step.input || 'none'} / mapped ${step.value ?? 'nothing'} / ${spent(step, i, all) ? 'again, limit reached' : (step.branch ?? 'stopped')}`
            }
          />
        ))}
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
              : run.transition
                ? `Monitor ${run.transition}. Mesa could not confirm an Inbox notification.`
                : 'No change in health.'
          }
        />
      </ul>
      {id && !run.passed && !run.cancelled && (
        <DiagnosisPanel key={id} run={run} id={id} pending={pending} send={send} open={open} />
      )}
    </>
  );
}
