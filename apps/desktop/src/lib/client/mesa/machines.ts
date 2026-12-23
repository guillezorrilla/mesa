import type { Machine, MachineList, MachineTest } from '@mesa/core';
import { command, commandWith } from '../spec';

const one = <T>(verb: string) =>
  commandWith<{ name: string }, T>(({ name }) => ['machines', verb, '--', name]);

/** The machines this Mac knows: asked of the Mac's own Mesa, whatever the window shows. */
export const machinesCommands = {
  'machines.list': command<MachineList>('machines', 'list'),
  'machines.hosts': command<string[]>('machines', 'hosts'),
  'machines.add': commandWith<{ alias: string; profile: string }, Machine>(({ alias, profile }) => [
    'machines',
    'add',
    `--machine-profile=${profile}`,
    '--',
    alias,
  ]),
  'machines.test': one<MachineTest>('test'),
  'machines.remove': one<Machine>('remove'),
};
