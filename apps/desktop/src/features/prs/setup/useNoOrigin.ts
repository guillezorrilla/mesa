import type { PrSetupRow } from '@mesa/core';
import { useOptional } from '@/lib/calls/useCommand';

/** Whether `row` is of a project only on this Mac: its folder has no origin, here or elsewhere. */
export const hasNoOrigin = (row: PrSetupRow | undefined) =>
  !!row && !row.provider && !row.elsewhere;

/** Whether `project` has no origin, as `mesa prs setup` reads it; false until it answers. */
export function useNoOrigin(project: string) {
  const setup = useOptional('prs.setup', { project });
  return hasNoOrigin(setup.data?.find((row) => row.project === project));
}
