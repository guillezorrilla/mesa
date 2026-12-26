import type { Agent, SessionModel } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { ModelField } from '@/features/models/ModelField';
import { useDefaultAgent } from '@/features/models/useDefaultAgent';
import { useOptional } from '@/lib/calls/useCommand';
import { CHILD_START_HINT } from '../../start/useStartSession';

const EFFORTS = [
  ['', 'Default'],
  ['low', 'Low'],
  ['medium', 'Medium'],
  ['high', 'High'],
] as const;

/** Starts a worker of a session (`mesa worker`): its task, in a new worktree, briefed to report. */
export function WorkerDialog(props: {
  sessionId: string;
  parentAgent: Agent | 'terminal';
  project: string;
  /** The bot the session is of, whose agent and worker model its workers take. */
  bot?: string | undefined;
  disabled: boolean;
  onStart: (task: string, how: SessionModel) => void;
  onCancel: () => void;
}) {
  const [picked, setPicked] = useState<string>();
  const bots = useOptional('bots.list').data;
  const bot = props.bot ? bots?.find(({ name }) => name === props.bot) : undefined;
  const own = useDefaultAgent(props.project);
  const agent =
    bot?.agent ?? (props.parentAgent === 'terminal' ? own : props.parentAgent) ?? 'claude';
  const model = picked ?? bot?.workerModel ?? '';
  const select = (name: string, label: string, options: readonly (readonly [string, string])[]) => (
    <div className="grid gap-2">
      <Label htmlFor={`worker-${name}`}>{label}</Label>
      <NativeSelect id={`worker-${name}`} name={name} data-testid={`worker-${name}`}>
        {options.map(([value, text]) => (
          <option key={value} value={value}>
            {text}
          </option>
        ))}
      </NativeSelect>
    </div>
  );
  return (
    <ActionDialog
      testId="worker-dialog"
      title="New worker"
      description={`A child of ${props.sessionId} on ${props.project}, in its own worktree.`}
      submit={{ label: 'Start', testId: 'worker-submit', disabled: props.disabled }}
      onSubmit={(form) => {
        const data = new FormData(form);
        const effort = String(data.get('effort') ?? '');
        props.onStart(String(data.get('task') ?? ''), {
          ...(model ? { model } : {}),
          ...(effort ? { effort } : {}),
        });
      }}
      onCancel={props.onCancel}
    >
      <div className="grid gap-2">
        <Label htmlFor="worker-task">Task</Label>
        <Textarea id="worker-task" name="task" data-testid="worker-task" rows={4} required />
        <p className="text-xs text-muted-foreground">{CHILD_START_HINT}.</p>
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)_7rem] gap-3">
        <div className="grid gap-2">
          <Label htmlFor="worker-model">Model</Label>
          <ModelField
            id="worker-model"
            framed
            label="Model"
            value={{ agent, model }}
            onChange={(next) => setPicked(next.model)}
          />
        </div>
        {select('effort', 'Effort', EFFORTS)}
      </div>
    </ActionDialog>
  );
}
