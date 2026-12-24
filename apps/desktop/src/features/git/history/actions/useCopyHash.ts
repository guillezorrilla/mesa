import type { GitGraphCommit } from '@mesa/core';
import { useCopyText } from '@/lib/calls/useCopyText';

/** Puts a commit's hash on the clipboard, and says so. */
export function useCopyHash() {
  const copy = useCopyText();
  return ({ oid }: Pick<GitGraphCommit, 'oid'>) => void copy(oid, oid.slice(0, 7), 'the hash');
}
