import type { SetupStep } from '@mesa/core';
import { AgentRow } from './AgentRow';

/** The agents' sign-ins on a machine, one under the other. */
export function AgentRows(props: {
  machine: string;
  /** What opens a terminal on the machine. */
  terminal: string;
  steps: readonly SetupStep[];
  /** Reads the machine again, and ends once it did. */
  onDone: () => Promise<unknown>;
}) {
  return (
    <ul className="divide-y overflow-hidden rounded-lg border">
      {props.steps.map((step) => (
        <AgentRow
          key={step.id}
          machine={props.machine}
          terminal={props.terminal}
          step={step}
          onDone={props.onDone}
        />
      ))}
    </ul>
  );
}
