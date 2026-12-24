import type {
  CommitName,
  MachineCode,
  MachineConnect,
  MachineList,
  MachineRemoved,
  MachineSetup,
  MachineTest,
  VaultCopy,
} from '@mesa/core';
import { command, commandWith, commandWithStdin } from '../spec';

type Named = { name: string };

const one = <T>(...verb: string[]) =>
  commandWith<Named, T>(({ name }) => ['machines', ...verb, '--', name]);

/** The machines this Mac knows: asked of the Mac's own Mesa, whatever the window shows. */
export const machinesCommands = {
  'machines.list': command<MachineList>('machines', 'list'),
  'machines.hosts': command<string[]>('machines', 'hosts'),
  /** Goes on with `to` up to what the person gives: their password goes on stdin, with the key they said yes to. */
  'machines.connect': commandWithStdin<
    { to: string; trust?: string | undefined; password?: string | undefined },
    MachineConnect
  >(
    ({ to, trust, password }) => [
      'machines',
      'connect',
      ...(trust ? [`--trust=${trust}`] : []),
      ...(password ? ['--password'] : []),
      '--',
      to,
    ],
    ({ password }) => (password ? `${password}\n` : ''),
  ),
  'machines.test': one<MachineTest>('test'),
  'machines.remove': one<MachineRemoved>('remove'),
  'machines.setup': one<MachineSetup>('setup'),
  /** `also` is the address of a project that is not there yet. */
  'machines.code': commandWith<Named & { also?: string | undefined }, MachineCode>(
    ({ name, also }) => ['machines', 'code', ...(also ? [`--also=${also}`] : []), '--', name],
  ),
  'machines.code.out': commandWith<Named & { host: string }, { host: string }>(({ name, host }) => [
    'machines',
    'code',
    `--sign-out=${host}`,
    '--',
    name,
  ]),
  'machines.code.commits': commandWith<Named & { as: string; email: string }, CommitName>(
    ({ name, as, email }) => [
      'machines',
      'code',
      `--commit-name=${as}`,
      `--commit-email=${email}`,
      '--',
      name,
    ],
  ),
  'machines.vault.new': one<{ vault: string }>('vault', 'new'),
  'machines.vault.sync': one<VaultCopy>('vault', 'sync'),
};
