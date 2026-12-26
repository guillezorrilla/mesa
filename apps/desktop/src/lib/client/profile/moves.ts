import type { MoveEnd, MovePlan, ProjectMove } from '@mesa/core';
import { command, commandWith } from '../spec';

/** What a person chose to move, and to where. */
export type MoveChoice = {
  projects: string[];
  to: string;
  /** Where the target's new vault goes, when it gets one. */
  vault?: string;
  whole: boolean;
  /** What of the asked things goes along. */
  take: string[];
};

const move = (choice: MoveChoice, how: '--dry-run' | '--yes') => [
  'profile',
  'move',
  how,
  `--to=${choice.to}`,
  ...(choice.vault === undefined ? [] : [`--vault=${choice.vault}`]),
  ...(choice.whole ? ['--whole-vault'] : []),
  ...choice.take.map((key) => `--take=${key}`),
  '--',
  ...choice.projects,
];

const end = (how: 'finish' | 'undo') =>
  commandWith<{ id: string }, MoveEnd>(({ id }) => ['profile', 'moves', how, '--yes', '--', id]);

/** Moving projects to another profile (CONTEXT.md, Project move). */
export const movesCommands = {
  'moves.plan': commandWith<MoveChoice, MovePlan>((choice) => move(choice, '--dry-run')),
  'moves.copy': commandWith<MoveChoice, MovePlan>((choice) => move(choice, '--yes')),
  'moves.list': command<ProjectMove[]>('profile', 'moves'),
  'moves.finish': end('finish'),
  'moves.undo': end('undo'),
};
