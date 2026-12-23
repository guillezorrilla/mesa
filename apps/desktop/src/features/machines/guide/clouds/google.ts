import { type Cloud, connect, LEAVE } from './cloud';

/** As docs/spikes/mesa-on-a-vm.md ran it, checked against Google's docs on 2026-12-23. */
export const google: Cloud<'google'> = {
  id: 'google',
  name: 'Google Cloud',
  fields: ['name', 'project', 'zone', 'user'],
  cost: {
    title: 'About 31 USD for a full month, on 2026-12-23',
    line: '2 shared CPUs, 4 GB of memory and a 30 GB disk in us-central1, before tax: 0.034 USD an hour for the machine, 0.005 USD an hour for its address, 3.00 USD a month for the disk. Traffic out is about 0.12 USD a GiB after the first.',
    prices: [
      ['Machines', 'https://cloud.google.com/products/compute/pricing/general-purpose'],
      ['Disks', 'https://cloud.google.com/compute/disks-image-pricing'],
      ['Network', 'https://cloud.google.com/vpc/network-pricing'],
    ],
  },
  disk: 'Google encrypts the disk by itself.',
  parts: [
    {
      title: 'Be told what you spend',
      short: 'Money',
      steps: [
        {
          title: 'Check your billing account',
          line: 'The currency follows the country and cannot be changed later.',
          open: ['Open Billing', 'https://console.cloud.google.com/billing'],
        },
        {
          title: 'Create a budget',
          line: 'In Billing: Budgets & alerts, Create budget, with emails at 50, 90 and 100%. It only warns and stops nothing, and costs can show more than a day late.',
        },
        {
          title: 'Link the project <project> to billing',
          line: 'In Billing: My projects. Use a project made only for this, and check that no other one is linked.',
        },
      ],
    },
    {
      title: 'Close the network first',
      short: 'Network',
      steps: [
        {
          title: 'Turn on Compute Engine',
          line: 'Press Enable on the page.',
          open: [
            'Open Compute Engine API',
            'https://console.cloud.google.com/apis/library/compute.googleapis.com',
          ],
        },
        {
          title: "Let in only Google's gateway",
          line: 'A new project lets the whole internet reach SSH. Run these in Cloud Shell, one by one. The last must list allow-ssh-from-iap and default-allow-internal, no more.',
          open: ['Open Cloud Shell', 'https://shell.cloud.google.com'],
          commands: [
            'gcloud services enable iap.googleapis.com --project=<project>',
            'gcloud compute firewall-rules delete default-allow-ssh default-allow-rdp default-allow-icmp --project=<project> --quiet',
            'gcloud compute firewall-rules create allow-ssh-from-iap --project=<project> --network=default \\\n  --direction=INGRESS --action=ALLOW --rules=tcp:22 --source-ranges=35.235.240.0/20',
            'gcloud compute firewall-rules list --project=<project>',
          ],
        },
      ],
    },
    {
      title: 'Make the machine',
      short: 'Machine',
      steps: [
        {
          title: 'Sign in on this Mac',
          line: 'In Terminal, with the gcloud tool installed. Keep this Terminal window for the next steps.',
          open: ['Get gcloud', 'https://docs.cloud.google.com/sdk/docs/install-sdk'],
          commands: [
            'export CLOUDSDK_CONFIG=$HOME/.config/mesa-<name>\ngcloud auth login && gcloud config set project <project>',
          ],
        },
        {
          title: 'Create it',
          line: 'Programs on it get no access to your cloud account.',
          commands: [
            'gcloud compute instances create <name> --project=<project> --zone=<zone> --machine-type=e2-medium \\\n  --image-family=ubuntu-2404-lts-amd64 --image-project=ubuntu-os-cloud \\\n  --boot-disk-size=30GB --boot-disk-type=pd-balanced --boot-disk-auto-delete \\\n  --no-service-account --no-scopes',
          ],
          trial: '--max-run-duration=12h --instance-termination-action=DELETE',
        },
        {
          title: 'Make a key for it',
          line: 'It asks for a passphrase.',
          commands: ['mkdir -p ~/.ssh && ssh-keygen -t ed25519 -f ~/.ssh/<name>'],
        },
        {
          title: 'Give the machine the key',
          commands: [
            'echo "<user>:$(cat ~/.ssh/<name>.pub)" > ~/.ssh/<name>.google\ngcloud compute instances add-metadata <name> --project=<project> --zone=<zone> --metadata-from-file=ssh-keys=$HOME/.ssh/<name>.google',
          ],
        },
      ],
    },
    connect({
      proxy:
        'env CLOUDSDK_CONFIG=$HOME/.config/mesa-<name> gcloud compute start-iap-tunnel <name> 22 --listen-on-stdin --project=<project> --zone=<zone>',
    }),
  ],
  remove: [
    ...LEAVE,
    {
      title: 'Delete the machine with its disk',
      line: 'In Terminal on this Mac. Stopping it is not enough: its disk still costs.',
      commands: [
        'export CLOUDSDK_CONFIG=$HOME/.config/mesa-<name>\ngcloud compute instances delete <name> --project=<project> --zone=<zone> --delete-disks=all',
      ],
    },
    {
      title: 'See that nothing is left that costs',
      line: 'Each must list 0 items.',
      commands: [
        'for what in instances disks addresses snapshots; do\n  gcloud compute $what list --project=<project>\ndone\ngcloud compute images list --no-standard-images --project=<project>',
      ],
    },
  ],
};
