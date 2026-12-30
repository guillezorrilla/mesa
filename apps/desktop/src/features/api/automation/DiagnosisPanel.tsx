import {
  AGENT_LABELS,
  AGENT_NAMES,
  type Agent,
  type ApiAutomationAction,
  type ApiMonitorRun,
  supportsAgentCapability,
} from '@mesa/core/browser';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { useOptional } from '@/lib/calls/useCommand';

type Input = NonNullable<ApiMonitorRun['diagnosis']>['input'];

/** Every field the agent reads, and nothing it does not. */
const shown = ({ statuses, mapped, branch, verification, steps }: Input) =>
  [
    `HTTP ${statuses.map((status) => status ?? 'none').join(', ')}`,
    `mapped ${mapped}`,
    `branch ${branch ?? 'none'}`,
    `verification ${verification ?? 'none'}`,
    ...(steps ?? []).map(
      (step, i) =>
        `call ${i + 1} HTTP ${step.status ?? 'none'}${step.unmatched ? ' unmatched' : ''} ${step.branch ?? 'stopped'}`,
    ),
  ].join(' / ');

const inputOf = (run: ApiMonitorRun): Input => ({
  statuses: run.attempts.map((attempt) => attempt.status),
  mapped: run.mapped,
  branch: run.branch,
  verification: run.verification?.status ?? null,
  steps: run.steps,
});

/** An agent task on one failed run: what it reads, the person's approval, and its kept answer. */
export function DiagnosisPanel({
  run,
  id,
  pending,
  send,
}: {
  run: ApiMonitorRun;
  id: string;
  pending: boolean;
  send: (action: ApiAutomationAction) => void;
}) {
  const defaultAgent = useAgentOf(undefined);
  const [choice, choose] = useState<Agent>();
  const { data: agents } = useOptional('agents.list');
  const available = AGENT_NAMES.filter(
    (name) => agents?.[name]?.installed && supportsAgentCapability(name, 'headless'),
  );
  const agent = available.find((name) => name === (choice ?? defaultAgent));
  const { diagnosis } = run;
  return (
    <div className="grid gap-2 border-t pt-3">
      <p>Ask which part to check first. The agent receives only these run details.</p>
      {agent === 'antigravity' && (
        <p className="text-muted-foreground text-xs">Antigravity CLI can search the web.</p>
      )}
      <code className="break-words text-xs">{shown(diagnosis?.input ?? inputOf(run))}</code>
      <div className="flex flex-wrap items-center gap-2">
        <NativeSelect
          aria-label="Diagnosis agent"
          disabled={pending}
          value={agent ?? ''}
          onChange={(e) => choose(e.target.value as Agent)}
        >
          {!agent && (
            <option value="" disabled>
              {agents && !available.length ? 'No supported agents installed' : 'Choose an agent'}
            </option>
          )}
          {available.map((name) => (
            <option key={name} value={name}>
              {AGENT_LABELS[name]}
            </option>
          ))}
        </NativeSelect>
        <Button
          size="sm"
          variant="outline"
          className="justify-self-start"
          disabled={pending || !agent}
          onClick={() => {
            if (agent)
              send({
                action: 'diagnose',
                id,
                agent,
                approved: true,
                runId: crypto.randomUUID(),
              });
          }}
        >
          Approve diagnosis
        </Button>
      </div>

      {diagnosis && (
        <p role="status">
          {AGENT_LABELS[diagnosis.agent]} / {diagnosis.output}
        </p>
      )}
    </div>
  );
}
