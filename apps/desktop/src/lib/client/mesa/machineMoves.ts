import type {
  MachineMove,
  MachineMoveEnd,
  MachineMovePart,
  MachineMovePlan,
  MachineMoveUse,
} from '@mesa/core';
import { command, commandWith } from '../spec';

/** What of this Mac goes to a machine. */
export type MachineMoveChoice = {
  projects: readonly string[];
  without: readonly MachineMovePart[];
  /** Of what it asked about, by `MoveUnit.key`. */
  take: readonly string[];
};

const move =
  (end: string) =>
  ({ name, projects, without, take }: MachineMoveChoice & { name: string }) => [
    'machines',
    'move',
    ...(projects.length ? projects.map((each) => `--only=${each}`) : ['--no-projects']),
    ...without.map((part) => `--without=${part}`),
    ...take.map((key) => `--take=${key}`),
    end,
    '--',
    name,
  ];
const end = (verb: string) => (args: { name: string }) => [
  'machines',
  'moves',
  verb,
  '--yes',
  '--',
  args.name,
];

/** Moves from this Mac to one of its machines: asked of the Mac's own Mesa, whatever the window shows. */
export const machineMovesCommands = {
  'machines.moves': command<MachineMove[]>('machines', 'moves'),
  'machines.moves.plan': commandWith<MachineMoveChoice & { name: string }, MachineMovePlan>(
    move('--dry-run'),
  ),
  'machines.moves.copy': commandWith<MachineMoveChoice & { name: string }, MachineMovePlan>(
    move('--yes'),
  ),
  'machines.moves.undo': commandWith<{ name: string }, MachineMoveEnd>(end('undo')),
  'machines.moves.use': commandWith<{ name: string }, MachineMoveUse>(end('use')),
};
