import type { ApiCollection, ApiImport, ApiReconciled } from '@mesa/core/browser';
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
  Location & { target?: string; base?: string; snapshot?: string },
  {
    draft: ApiImport;
    target: string | null;
    base?: { target: string; collections: ApiCollection[] } | null;
    snapshot: string;
  }
>(() => ['api', 'handoff'], JSON.stringify);

/** Compares two copies and returns the local one with only the accepted changes. Saves nothing. */
export const reconcileHandoff = commandWithStdin<
  { local: ApiCollection; incoming: ApiCollection; base?: ApiCollection[]; accept: string[] },
  ApiReconciled
>(
  () => ['api', 'handoff'],
  (reconcile) => JSON.stringify({ reconcile }),
);
