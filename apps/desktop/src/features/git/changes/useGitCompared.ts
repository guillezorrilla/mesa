import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { type DiffFile, diffFiles, pathsOf } from '../diff/diffFiles';
import type { DiffLook } from '../diff/look/diffLook';
import { useDiffStack } from '../diff/stack/useDiffStack';

/** What a checkout holds that `base` lacks, read as `look` asks, and where the person is in it. */
export function useGitCompared(
  target: { project: string; checkout?: string },
  base: string,
  { ignoreSpace, collapse }: DiffLook,
) {
  // With a base Git reads the staged changes and the new files as well.
  const read = { ...target, base, ignoreSpace };
  const diff = useCommand('git.diff', { ...read, full: !collapse });
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const run = useRun();
  const stack = useDiffStack(
    diffFiles(diff.data?.rows ?? []),
    `checkout:${target.project}:${target.checkout ?? ''}:${base}`,
  );
  return {
    diff,
    stack,
    omitted: diff.data?.omitted ?? 0,
    fontSize: appearance.diffFontSize,
    readWhole: async (file: DiffFile) =>
      (await run('git.diff', { ...read, paths: pathsOf(file), full: true }))?.rows,
    imageOf: () => ({ ...target, before: diff.data?.mergeBase ?? base }),
  };
}
