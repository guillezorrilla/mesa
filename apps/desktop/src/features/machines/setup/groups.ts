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
    line: 'Paste one command in Terminal on this Mac. It may ask for your password on the machine.',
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

const settled = (step: SetupStep) => step.state === 'done' || step.state === 'skipped';

/** Whether a part needs nothing more: one agent is enough, the phone is optional, the rest counts. */
export const groupDone = (id: GroupId, steps: readonly SetupStep[]) =>
  steps.every((step) => settled(step) || step.id === 'phone') ||
  (id === 'agents' && steps.some((step) => step.state === 'done'));
