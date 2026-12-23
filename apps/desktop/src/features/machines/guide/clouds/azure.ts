import { type Cloud, connect, KEY, LEAVE } from './cloud';

const PORTAL = ['Open Azure', 'https://portal.azure.com'] as const;

/** From Microsoft's docs, read on 2026-12-23; not run. */
export const azure: Cloud<'azure'> = {
  id: 'azure',
  name: 'Microsoft Azure',
  user: 'azureuser',
  fields: ['name'],
  cost: {
    title: 'About 34 USD for a full month, on 2026-12-23',
    line: '2 shared CPUs, 4 GB of memory and a 30 GB standard SSD in East US, before tax: 0.038 USD an hour for the machine, 0.005 USD an hour for its address, 2.40 USD a month for the disk. Traffic out is 0.087 USD a GB after 100 GB a month.',
    prices: [
      ['Machines', 'https://azure.microsoft.com/pricing/details/virtual-machines/linux/'],
      ['Disks', 'https://azure.microsoft.com/pricing/details/managed-disks/'],
      ['Traffic', 'https://azure.microsoft.com/pricing/details/bandwidth/'],
    ],
  },
  disk: 'Azure encrypts the disk by itself.',
  parts: [
    {
      title: 'Before the machine',
      short: 'Prepare',
      steps: [
        {
          title: 'Create a budget',
          line: 'Subscriptions, your subscription, Budgets, Add. Set an amount and your email. It only warns and stops nothing, and costs can show a day late. A new subscription can take two days to allow one.',
          open: PORTAL,
        },
        KEY,
        {
          title: 'Give Azure the key',
          line: 'Search for SSH keys, then Create. Make a new resource group named <name> and pick a region, for all that follows. Name the key <name>, choose Upload existing public key and paste it.',
          open: PORTAL,
        },
      ],
    },
    {
      title: 'Close the network first',
      short: 'Network',
      steps: [
        {
          title: 'Make a network security group',
          line: 'Search for Network security groups, then Create. Resource group <name>, the same region, and name it <name>.',
          open: PORTAL,
        },
        {
          title: 'Let in only you',
          line: 'Open it: Inbound security rules, Add. Source: My IP address. Destination port 22, protocol TCP, Allow.',
        },
      ],
    },
    {
      title: 'Make the machine',
      short: 'Machine',
      steps: [
        {
          title: 'Start a new virtual machine',
          line: 'Virtual machines, Create. Resource group <name>, the same region, and name it <name>. Image: Ubuntu Server 24.04 LTS. Size: Standard_B2als_v2.',
          open: PORTAL,
        },
        {
          title: 'Choose the key',
          line: 'SSH public key, user name azureuser, Use existing key stored in Azure, <name>. Public inbound ports: None.',
        },
        {
          title: 'Disk and network',
          line: 'In Disks: Standard SSD, and Delete with VM. In Networking: NIC network security group Advanced, choose <name>, and check Delete public IP and NIC when VM is deleted.',
        },
        {
          title: 'Give it no access to your account',
          line: 'In Management: leave system assigned managed identity and the sign-in with Microsoft Entra ID off. Then Review + create, Create.',
        },
        {
          title: 'Copy its address',
          line: 'Open the machine. Its public IP address is on the first page.',
        },
      ],
    },
    connect({
      moved:
        'Network security groups, <name>, Inbound security rules: open the rule, choose My IP address again, and Save.',
    }),
  ],
  remove: [
    ...LEAVE,
    {
      title: 'Delete the resource group <name>',
      line: 'It holds the machine, its disk and its address, and everything else you put in it. Open it, Delete resource group, and type its name.',
      open: PORTAL,
    },
    {
      title: 'See that nothing is left that costs',
      line: 'Look in All resources. Disks, public IP addresses and snapshots must be gone.',
    },
  ],
};
