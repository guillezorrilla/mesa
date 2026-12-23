import type {
  Machine,
  MachineList,
  MachineSetup,
  MachineTest,
  SetupStepId,
  VaultCopy,
} from '@mesa/core';
import { command, commandWith } from '../spec';

type Named = { name: string };

const one = <T>(...verb: string[]) =>
  commandWith<Named, T>(({ name }) => ['machines', ...verb, '--', name]);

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
  'machines.try': one<MachineTest>('test', '--new'),
  'machines.remove': one<Machine>('remove'),
  'machines.setup': commandWith<
    Named & { skip?: SetupStepId | undefined; unskip?: SetupStepId | undefined },
    MachineSetup
  >(({ name, skip, unskip }) => [
    'machines',
    'setup',
    ...(skip ? [`--skip=${skip}`] : []),
    ...(unskip ? [`--unskip=${unskip}`] : []),
    '--',
    name,
  ]),
  'machines.vault.new': one<{ vault: string }>('vault', 'new'),
  'machines.vault.send': one<{ vault: string }>('vault', 'send', '--yes'),
  'machines.vault.sync': one<VaultCopy>('vault', 'sync'),
  /** On the machine, though the window may show another place. */
  'machines.restart': commandWith<Named, unknown>(({ name }) => [
    `--machine=${name}`,
    'automations',
    'install',
  ]),
  'machines.clone': commandWith<Named & { url: string }, unknown>(({ name, url }) => [
    `--machine=${name}`,
    'projects',
    'clone',
    '--',
    url,
  ]),
};
