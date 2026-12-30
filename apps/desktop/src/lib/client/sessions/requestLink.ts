import type { SharedRequestTemplate } from '@mesa/core';
import type { ApiRequest } from '@mesa/core/browser';
import { commandWithStdin } from '../spec';

type Draft = { request: ApiRequest; project?: string; includePaths: boolean };
type Destination = {
  audience: 'link' | 'company';
  store: string;
  days: number;
  own: boolean;
  ownServer: boolean;
};

const command = ({ project, includePaths }: Draft) => [
  'share',
  'request',
  ...(includePaths ? ['--paths'] : []),
  ...(project ? [`--project=${project}`] : []),
];
const stdin = ({ request }: Draft) => JSON.stringify(request);

export const requestLinkCommands = {
  'share.requestPreview': commandWithStdin<
    Draft,
    Destination & { template: SharedRequestTemplate; expect: string; reads: string }
  >(command, stdin),
  'share.requestPublish': commandWithStdin<
    Draft & { expect: string },
    Destination & { link: string; id: string; expiresAt: string }
  >((args) => [...command(args), '--yes', `--expect=${args.expect}`], stdin),
};
