import type { SetupStep, SetupStepId } from '@mesa/core';

export type GroupId = 'ready' | 'notes' | 'agents' | 'start';

/** A setup's steps in the four parts a person does them in. */
export const GROUPS: readonly {
  id: GroupId;
  title: string;
  line: string;
  steps: readonly SetupStepId[];
}[] = [
  {
    id: 'ready',
    title: 'Get the machine ready',
    line: 'Paste what shows here in Terminal on this Mac, then check. It may ask for your password on the machine.',
    steps: ['mesa', 'tools', 'stay'],
  },
  {
    id: 'notes',
    title: 'Notes and restarts',
    line: 'Pick where its notes start. Mesa does the rest.',
    steps: ['vault', 'restart', 'copy'],
  },
  {
    id: 'agents',
    title: 'Sign in to an agent',
    line: 'One is enough, and you can add the others later. The sign-in stays on the machine.',
    steps: ['claude', 'antigravity', 'codex'],
  },
  {
    id: 'start',
    title: 'Start working',
    line: 'Bring a project, and reach the machine from your phone if you like.',
    steps: ['project', 'phone'],
  },
];

/** Those of a setup's `steps` that are in the part `id`. */
export const stepsOf = (id: GroupId, steps: readonly SetupStep[] = []) =>
  steps.filter((step) => GROUPS.find((group) => group.id === id)?.steps.includes(step.id));

/** Whether a step is still to do, now or after an earlier one. */
export const isLeft = ({ state }: SetupStep) => state === 'todo' || state === 'waits';
