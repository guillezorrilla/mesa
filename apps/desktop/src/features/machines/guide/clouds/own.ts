import { type Cloud, connect } from './cloud';

export const own: Cloud<'own'> = {
  id: 'own',
  name: 'I already have one',
  line: 'Any Ubuntu 24.04 computer you can sign in to',
  fields: ['name', 'ip', 'user'],
  disk: 'See that its disk is encrypted, and that SSH does not answer the whole internet.',
  parts: [
    {
      title: 'Give it a key',
      short: 'Key',
      steps: [
        {
          title: 'Make a key for this machine',
          line: 'In Terminal on this Mac. It asks for a passphrase.',
          commands: ['mkdir -p ~/.ssh && ssh-keygen -t ed25519 -f ~/.ssh/<name>'],
        },
        {
          title: 'Send it to the machine',
          line: 'It signs in the way you do today, once.',
          commands: ['ssh-copy-id -i ~/.ssh/<name>.pub <user>@<ip>'],
        },
      ],
    },
    connect(),
  ],
};
