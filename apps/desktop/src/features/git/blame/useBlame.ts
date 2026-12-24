import { useOptional } from '@/lib/calls/useCommand';

/** A file of a checkout; no `checkout`: the project's own folder. */
export type FileAt = { project: string; checkout?: string; path: string };

/** Who last changed each line of a file, read as it mounts; no data for one the last commit does not have. */
export const useBlame = ({ project, checkout, path }: FileAt) =>
  useOptional('git.blame', { project, checkout, path });
