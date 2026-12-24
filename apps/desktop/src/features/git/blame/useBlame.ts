import { useOptional } from '@/lib/calls/useCommand';

/** A file of a checkout; no `checkout`: the project's own folder. */
export type FileAt = { project: string; checkout?: string; path: string };

/** Who last changed each line of a file, read once as it mounts; none for a file no commit holds. */
export function useBlame({ project, checkout, path }: FileAt) {
  const ranges = useOptional('git.blame', { project, checkout, path }).data?.ranges;
  return ranges?.some((range) => range.commit) ? ranges : undefined;
}
