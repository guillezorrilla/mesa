import { type Cloud, connect, KEY, LEAVE } from './cloud';

const PROJECTS = ['Open Projects', 'https://console.hetzner.com/projects'] as const;

/** From Hetzner's docs, read on 2026-12-23; not run. */
export const hetzner: Cloud<'hetzner'> = {
  id: 'hetzner',
  name: 'Hetzner',
  user: 'mesa',
  fields: ['name'],
  cost: {
    title: 'About 6 EUR for a full month, on 2026-12-23',
    line: 'The CX23 in Germany or Finland, with 2 CPUs, 4 GB of memory, a 40 GB disk and its address, before tax: 5.99 EUR a month, 0.0096 EUR an hour. It was sold out on that day. The CPX22, with an 80 GB disk, is 16.99 EUR. 20 TB of traffic is included.',
    prices: [
      ['CX machines', 'https://www.hetzner.com/cloud/cost-optimized/'],
      ['CPX machines', 'https://www.hetzner.com/cloud/regular-performance/'],
    ],
  },
  disk: 'Hetzner leaves the encryption of the disk to you, and this guide does not set it up. Choose another cloud when that matters.',
  parts: [
    {
      title: 'Before the machine',
      short: 'Prepare',
      steps: [
        {
          title: 'Set a cost alert',
          line: "Click your project's numbers to get an email at an amount. It only warns and stops nothing.",
          open: ['Open Usage', 'https://console.hetzner.com/usage'],
        },
        KEY,
        {
          title: 'Give Hetzner the key',
          line: 'Open your project, then Security, SSH keys, Add SSH key. Paste the key and name it <name>.',
          open: PROJECTS,
        },
      ],
    },
    {
      title: 'Close the network first',
      short: 'Network',
      steps: [
        {
          title: 'Let in only you',
          line: 'Firewalls, Create Firewall. Keep one inbound rule, TCP port 22, and make your own address its only source: take out Any IPv4 and Any IPv6. Add no outbound rule. Name it <name>. This prints your address:',
          open: PROJECTS,
          commands: ['curl -4 https://checkip.amazonaws.com'],
        },
      ],
    },
    {
      title: 'Make the machine',
      short: 'Machine',
      steps: [
        {
          title: 'Press Add server',
          line: 'In your project, under Servers. Image: Ubuntu 24.04. Type: CX23, or CPX22 when that one is sold out.',
          open: PROJECTS,
        },
        {
          title: 'Choose your key and your firewall',
          line: 'Both are named <name>, and both now: the console cannot add a key later. Keep the public IPv4 address on.',
        },
        {
          title: 'Create it',
          line: 'Name it <name> and press Create & Buy now. Then copy its IPv4 address. Put no Hetzner API token on it: that would open your account.',
        },
      ],
    },
    {
      title: 'Make a user only for Mesa',
      short: 'User',
      steps: [
        { title: 'Give its address', line: 'Only to fill in the next step.', ask: 'ip' },
        {
          title: 'Sign in as root',
          line: 'In Terminal on this Mac.',
          commands: ['ssh -i ~/.ssh/<name> root@<ip>'],
        },
        {
          title: 'Make the user',
          line: 'On the machine. The first asks for a password, which sudo asks you for later. The last gives the user your key. Then type exit.',
          commands: [
            'adduser <user>',
            'usermod -aG sudo <user>',
            'install -d -m 700 -o <user> -g <user> /home/<user>/.ssh\ninstall -m 600 -o <user> -g <user> /root/.ssh/authorized_keys /home/<user>/.ssh/',
          ],
        },
      ],
    },
    connect({
      moved: 'Open the firewall <name> in your project and change the source of its rule.',
    }),
  ],
  remove: [
    ...LEAVE,
    {
      title: 'Delete the server',
      line: 'Servers, <name>, Delete. Turning it off does not stop the cost.',
      open: PROJECTS,
    },
    {
      title: 'See that nothing is left that costs',
      line: 'Look for Primary IPs, volumes, snapshots and Floating IPs in the project: one left over still costs. Then look at the usage page.',
      open: ['Open Usage', 'https://console.hetzner.com/usage'],
    },
  ],
};
