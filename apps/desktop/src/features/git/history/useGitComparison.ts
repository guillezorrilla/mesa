import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { type DiffFile, diffFiles, pathsOf } from '../diff/diffFiles';
import type { DiffLook } from '../diff/look/diffLook';
import { useDiffStack } from '../diff/stack/useDiffStack';

/** The changes between two refs, read as `look` asks, and where the person is in them. */
export function useGitComparison(
  target: { project: string; checkout?: string },
  { base, head, paths }: { base: string; head: string; paths?: string[] },
  { ignoreSpace, collapse }: DiffLook,
) {
  const read = { ...target, base, head, paths, ignoreSpace };
  const compared = useCommand('git.compare', { ...read, full: !collapse });
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const run = useRun();
  const place = `compare:${target.project}:${base}:${head}`;
  const stack = useDiffStack(diffFiles(compared.data?.rows ?? []), place, { list: false });
  const sum = (side: 'added' | 'removed') => stack.files.reduce((all, file) => all + file[side], 0);
  return {
    data: compared.data,
    error: compared.error,
    stack,
    added: sum('added'),
    removed: sum('removed'),
    fontSize: appearance.diffFontSize,
    readWhole: async (file: DiffFile) =>
      (await run('git.compare', { ...read, paths: pathsOf(file), full: true }))?.rows,
    imageOf: () => ({ ...target, before: base, after: head }),
  };
}
