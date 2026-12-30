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

/** Where to change what the agent named. A transport failure has no setting. */
const FIX = { route: 'Mock', example: 'Mock', mapping: 'Flow' } as const;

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
  open,
}: {
  run: ApiMonitorRun;
  id: string;
  pending: boolean;
  send: (action: ApiAutomationAction) => void;
  open: (tab: 'Mock' | 'Flow') => void;
}) {
  const defaultAgent = useAgentOf(undefined);
  const [choice, choose] = useState<Agent>();
  const { data: agents } = useOptional('agents.list');
  const available = AGENT_NAMES.filter(
    (name) => agents?.[name]?.installed && supportsAgentCapability(name, 'headless'),
  );
  const agent = available.find((name) => name === (choice ?? defaultAgent));
  const { diagnosis } = run;
  const fix =
    diagnosis && diagnosis.output in FIX ? FIX[diagnosis.output as keyof typeof FIX] : undefined;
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
        <div className="flex flex-wrap items-center gap-2">
          <p role="status">
            {AGENT_LABELS[diagnosis.agent]} / {diagnosis.output}
          </p>
          {fix && (
            <Button size="sm" variant="outline" onClick={() => open(fix)}>
              Open {fix}
            </Button>
          )}
        </div>
      )}
    </div>
  );
}
