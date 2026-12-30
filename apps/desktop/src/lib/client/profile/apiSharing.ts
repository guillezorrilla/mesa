import type { ApiImport } from '@mesa/core/browser';
import { commandWithStdin } from '../spec';

type Location = { repository: string; file: string };
type Handoff = {
  mesaWorkspace: number;
  origin: NonNullable<ApiImport['handoff']>;
  collections: unknown[];
};

export const shareWorkspace = commandWithStdin<
  {
    workspace: string;
    revision: number;
    author: string;
    includePaths: boolean;
    collections?: string[];
    destination?: Location;
    reviewed?: Handoff;
  },
  Handoff
>(() => ['api', 'share'], JSON.stringify);

export const readHandoff = commandWithStdin<
  Location & { target?: string; snapshot?: string },
  { draft: ApiImport; target: string | null; snapshot: string }
>(() => ['api', 'handoff'], JSON.stringify);
