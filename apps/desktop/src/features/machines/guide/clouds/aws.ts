import { type Cloud, connect, KEY, LEAVE } from './cloud';

const EC2 = ['Open EC2', 'https://console.aws.amazon.com/ec2/'] as const;

/** From AWS's docs, read on 2026-12-23; not run. */
export const aws: Cloud<'aws'> = {
  id: 'aws',
  name: 'Amazon Web Services',
  user: 'ubuntu',
  fields: ['name'],
  cost: {
    title: 'About 36 USD for a full month, on 2026-12-23',
    line: '2 CPUs, 4 GB of memory and a 30 GB disk in us-east-1, before tax: 0.042 USD an hour for the machine, 0.005 USD an hour for its address, 2.40 USD a month for the disk. Traffic out is 0.09 USD a GB after 100 GB a month.',
    prices: [
      ['Machines and traffic', 'https://aws.amazon.com/ec2/pricing/on-demand/'],
      ['Disks', 'https://aws.amazon.com/ebs/pricing/'],
      ['Addresses', 'https://aws.amazon.com/vpc/pricing/'],
    ],
  },
  disk: 'Amazon does not encrypt the disk until you turn it on, which is a step below.',
  parts: [
    {
      title: 'Before the machine',
      short: 'Prepare',
      steps: [
        {
          title: 'Create a budget',
          line: 'Budgets, Create budget, Use a template (simplified), Monthly cost budget. It only warns by email and stops nothing, and costs can show a day late.',
          open: ['Open Budgets', 'https://console.aws.amazon.com/cost-management/'],
        },
        KEY,
        {
          title: 'Give AWS the key',
          line: 'Pick a Region at the top right and stay in it. Then Key Pairs, Actions, Import key pair: name it <name>, paste the key, Import key pair.',
          open: EC2,
        },
        {
          title: 'Encrypt new disks',
          line: 'On the EC2 dashboard: Data protection and security, EBS encryption, Manage. Choose Enable, then Update EBS encryption. It is for this Region.',
          open: EC2,
        },
      ],
    },
    {
      title: 'Close the network first',
      short: 'Network',
      steps: [
        {
          title: 'Let in only you',
          line: 'Security groups, Create security group. Name it <name> and keep the default VPC. Add one inbound rule: type SSH, source My IP. Then Create security group.',
          open: ['Open VPC', 'https://console.aws.amazon.com/vpc/'],
        },
      ],
    },
    {
      title: 'Make the machine',
      short: 'Machine',
      steps: [
        {
          title: 'Start a new instance',
          line: 'Press Launch instance and name it <name>. Under Quick Start choose Ubuntu, version 24.04 LTS. Instance type: t3.medium. Key pair: <name>.',
          open: EC2,
        },
        {
          title: 'Use the closed network',
          line: 'In Network settings: Select existing security group, <name>. Press Edit and set Auto-assign public IP to Enable. In Configure storage, set 30 GiB of gp3.',
        },
        {
          title: 'Give it no access to your account',
          line: 'In Advanced details: IAM instance profile stays empty. Metadata version: V2 only (token required). Credit specification: Standard, so that hard work costs no more.',
        },
        {
          title: 'Press Launch instance',
          line: 'Then open Instances, select <name>, and copy its Public IPv4 address.',
        },
      ],
    },
    connect({
      moved:
        'Security groups, <name>, Edit inbound rules: choose My IP again, then Save rules. The machine gets another address too when you stop and start it: change HostName in ~/.ssh/config.',
    }),
  ],
  remove: [
    ...LEAVE,
    {
      title: 'Terminate the machine',
      line: 'Instances, select <name>, Instance state, Terminate (delete) instance. Stopping it is not enough: its disk still costs.',
      open: EC2,
    },
    {
      title: 'See that nothing is left that costs',
      line: 'Look in Volumes, Snapshots and Elastic IPs of this Region. AWS Global View shows every Region.',
      open: ['Open Global View', 'https://console.aws.amazon.com/ec2globalview/home'],
    },
  ],
};
