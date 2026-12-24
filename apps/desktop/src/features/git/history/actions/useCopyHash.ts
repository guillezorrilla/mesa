import type { GitGraphCommit } from '@mesa/core';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/** Puts a commit's hash on the clipboard, and says so. */
export function useCopyHash() {
  const { clipboard } = usePlatform();
  const toast = useToast();
  return ({ oid }: Pick<GitGraphCommit, 'oid'>) =>
    void clipboard.write(oid).then(
      () => toast(`Copied ${oid.slice(0, 7)}`, 'confirmation'),
      (error: unknown) => toast(`Could not copy the hash: ${String(error)}`, 'alert'),
    );
}
