import type { SetupStep } from '@mesa/core';
import { AgentRow } from '../signIn/AgentRow';
import type { GroupId } from './groups';
import { NotesGroup } from './NotesGroup';
import { ReadyGroup } from './ReadyGroup';
import { StartGroup } from './StartGroup';
import type { Look } from './useSetup';

export type GroupProps = {
  machine: string;
  /** This part's steps, as the machine shows them. */
  steps: readonly SetupStep[];
  /** What opens a terminal on the machine. */
  terminal: string;
  looking: boolean;
  /** Reads the machine again, once a step may be done. */
  onLook: Look;
  /** Shows the move of this Mac to it. */
  onMove: () => void;
};

/** What the open part of a setup holds. */
export function SetupGroup({ id, ...group }: GroupProps & { id: GroupId }) {
  if (id === 'ready') return <ReadyGroup {...group} />;
  if (id === 'notes') return <NotesGroup {...group} />;
  if (id === 'start') return <StartGroup {...group} />;
  return (
    <ul className="space-y-4">
      {group.steps.map((step) => (
        <AgentRow
          key={step.id}
          machine={group.machine}
          terminal={group.terminal}
          step={step}
          onDone={group.onLook}
        />
      ))}
    </ul>
  );
}
