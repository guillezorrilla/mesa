import type { VaultCopy } from '@mesa/core';
import { TriangleAlert } from 'lucide-react';
import { Muted } from '@/components/text/Muted';

const when = (at: string) =>
  new Date(at).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'medium' });

/** This Mac's copy of a machine's vault: where it is, when it was in step, and what stopped it. */
export function VaultCopyNote({ copy }: { copy: VaultCopy | undefined }) {
  if (!copy) return null;
  const { at, files, folder, why } = copy;
  return (
    <div data-testid="vault-copy" className="space-y-1">
      <Muted size="xs" className="select-text [overflow-wrap:anywhere]">
        A copy of its vault, only for reading, is in {folder}.
        {at && ` It was last in step on ${when(at)}.`}
      </Muted>
      {(files.length > 0 || why) && (
        <p role="status" className="flex gap-2 text-sm">
          <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
          <span className="min-w-0 [overflow-wrap:anywhere]">
            {why ??
              `The copy stands still, because it was changed here: ${files.join(', ')}. Nothing was written over. Move what you want to keep somewhere else, and the machine's note comes back.`}
          </span>
        </p>
      )}
    </div>
  );
}
