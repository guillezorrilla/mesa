import { sshLines } from '../sshLines';
import type { Field } from '../values';

/** One step. In its texts `<name>` and the other fields stand for the person's values. */
export type GuideStep = {
  title: string;
  line?: string;
  open?: readonly [label: string, url: string];
  commands?: string[];
  /** Makes a machine that costs money: how long it runs is chosen before the command shows, and this ends the command of one that deletes itself after 12 hours. */
  limit?: string;
  /** Asks for the machine's address. */
  ask?: 'ip';
  /** Tries the connection. */
  check?: boolean;
};
export type Part = { title: string; short: string; steps: GuideStep[] };

/** Where a machine can run, and how one is made there. */
export type Cloud<Id extends string = string> = {
  id: Id;
  name: string;
  line?: string;
  /** The user of its images, when the person does not choose it. */
  user?: string;
  fields: Field[];
  cost?: {
    title: string;
    line: string;
    prices: readonly (readonly [label: string, url: string])[];
  };
  /** What it does with the disk. */
  disk?: string;
  parts: Part[];
  remove?: GuideStep[];
};

export const KEY: GuideStep = {
  title: 'Make a key for this machine',
  line: 'In Terminal on this Mac. It asks for a passphrase. The second line copies the public half, which is the one to share.',
  commands: [
    'mkdir -p ~/.ssh && ssh-keygen -t ed25519 -f ~/.ssh/<name>',
    'pbcopy < ~/.ssh/<name>.pub',
  ],
};

const config = (proxy: string) => {
  const lines = sshLines({
    alias: '<name>',
    host: proxy ? '<name>' : '<ip>',
    user: '<user>',
    key: '~/.ssh/<name>',
  });
  return `cat >> ~/.ssh/config <<'EOF'\n\n${lines}${proxy && `\n  ProxyCommand ${proxy}`}\nEOF`;
};

/** The last part: the lines of the SSH config, and the first connection. */
export const connect = (of: { proxy?: string; moved?: string } = {}): Part => ({
  title: 'Connect this Mac to it',
  short: 'Connect',
  steps: [
    ...(of.proxy
      ? []
      : [
          {
            title: 'Give its address',
            line: 'Only to fill in the next step. Mesa does not keep it.',
            ask: 'ip' as const,
          },
        ]),
    {
      title: 'Add it to your SSH config',
      line: 'Paste this in Terminal on this Mac. Does the file have a Host <name> already? Then change that one, as SSH takes the first. Mesa never changes that file.',
      commands: [config(of.proxy ?? '')],
    },
    {
      title: 'Sign in once',
      line: 'In Terminal. The first line keeps the passphrase in your Keychain, so Mesa can connect. Say yes when the second asks if you trust the machine, then type exit.',
      commands: ['ssh-add --apple-use-keychain ~/.ssh/<name>', 'ssh <name>'],
    },
    ...(of.moved ? [{ title: 'When your own address changes', line: of.moved }] : []),
    { title: 'See that Mesa reaches it', check: true },
  ],
});

/** What comes before a machine is deleted. */
export const LEAVE: GuideStep[] = [
  {
    title: 'Sign out on the machine',
    line: 'Open it with ssh <name>. Unpair the phone and sign out of each agent. Deleting the disk does not end a sign-in.',
    commands: ['mesa phone unpair', 'claude auth logout', 'agy logout', 'codex logout'],
  },
  { title: 'Copy off what you want to keep' },
];
