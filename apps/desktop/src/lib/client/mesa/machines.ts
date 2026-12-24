import type {
  CommitName,
  GoogleDeleted,
  GoogleStand,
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

export type GoogleCreate = {
  name?: string | undefined;
  place?: string | undefined;
  /** One the person has; a new one without it. */
  project?: string | undefined;
  billing?: string | undefined;
  signIn?: boolean;
  /** A yes to rules of others that reach SSH there. */
  open?: boolean;
  /** The fingerprint they said yes to. */
  trust?: string | undefined;
  yes?: boolean;
  /** Never starts a new one, when it was deleted meanwhile. */
  goOn?: boolean;
};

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
  /** Creates one at Google, a part each time with `yes`; without it, it only looks. */
  'machines.create': commandWith<GoogleCreate, GoogleStand>((given) => [
    'machines',
    'create',
    'google',
    ...(['name', 'place', 'project', 'billing', 'trust'] as const).flatMap((flag) =>
      given[flag] ? [`--${flag}=${given[flag]}`] : [],
    ),
    ...(given.signIn ? ['--sign-in'] : []),
    ...(given.open ? ['--open-network'] : []),
    ...(given.yes ? ['--yes'] : []),
    ...(given.goOn ? ['--go-on'] : []),
  ]),
  /** Deletes one that Mesa made, with `yes`; without it, it says what is lost. */
  'machines.delete': commandWith<Named & { yes?: boolean; keepSignIn?: boolean }, GoogleDeleted>(
    ({ name, yes, keepSignIn }) => [
      'machines',
      'delete',
      ...(yes ? ['--yes'] : []),
      ...(keepSignIn ? ['--keep-sign-in'] : []),
      '--',
      name,
    ],
  ),
  'machines.test': one<MachineTest>('test'),
  'machines.remove': one<MachineRemoved>('remove'),
  'machines.setup': one<MachineSetup>('setup'),
  /** `also` is the address of a project that is not there yet. */
  'machines.code': commandWith<Named & { also?: string | undefined }, MachineCode>(
    ({ name, also }) => ['machines', 'code', ...(also ? [`--also=${also}`] : []), '--', name],
  ),
  /** With `account`, that one of several alone. */
  'machines.code.out': commandWith<
    Named & { host: string; account?: string | undefined },
    { host: string }
  >(({ name, host, account }) => [
    'machines',
    'code',
    `--sign-out=${host}`,
    ...(account ? [`--account=${account}`] : []),
    '--',
    name,
  ]),
  /** Chooses the account a project uses; one that cannot read it is refused. */
  'machines.code.use': commandWith<
    Named & { project: string; account: string },
    { project: string; account: string }
  >(({ name, project, account }) => [
    'machines',
    'code',
    `--use=${project}`,
    `--account=${account}`,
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
