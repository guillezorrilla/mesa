import { commandWithStdin } from '../spec';

export const shareWorkspace = commandWithStdin<
  { workspace: string; revision: number; author: string; includePaths: boolean },
  {
    mesaWorkspace: number;
    origin: { workspace: string; revision: number; author: string };
    collections: unknown[];
  }
>(
  () => ['api', 'share'],
  (input) => JSON.stringify(input),
);
