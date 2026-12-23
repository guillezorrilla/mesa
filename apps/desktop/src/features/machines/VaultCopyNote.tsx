import type { VaultCopy } from '@mesa/core';
import { TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import type { Place } from '@/lib/place/usePlace';

const when = (at: string) =>
  new Date(at).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'medium' });

/** This Mac's copy of a machine's vault: where it is, when it was in step, and what stopped it. */
export function VaultCopyNote(props: {
  machine: string;
  copy: VaultCopy | undefined;
  /** The window's, as Settings shows the list outside of it. */
  place: Pick<Place, 'mac' | 'refreshKnown'>;
}) {
  const { machine, copy } = props;
  const { mac, refreshKnown } = props.place;
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  if (!copy) return null;
  const { at, files, folder, why } = copy;
  return (
    <div data-testid="vault-copy" className="space-y-1">
      <Muted size="xs" className="select-text [overflow-wrap:anywhere]">
        A copy of its notes and attachments, only for reading, is in {folder}.
        {at && ` It was last in step on ${when(at)}.`}
      </Muted>
      {(files.length > 0 || why) && (
        <p role="status" className="flex gap-2 text-sm">
          <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
          <span className="min-w-0 [overflow-wrap:anywhere]">
            {why ??
              `The copy stands still, because it was changed here: ${files.join(', ')}. Nothing was written over. Move what you want to keep somewhere else, then press Check again.`}
          </span>
        </p>
      )}
      {(files.length > 0 || why) && (
        <Button
          size="sm"
          variant="outline"
          disabled={acting}
          onClick={() =>
            void act(async () => {
              setError(undefined);
              const synced = await mac?.call('machines.vault.sync', { name: machine });
              if (!synced?.ok) setError(synced?.error.message);
              await refreshKnown();
              return undefined;
            })
          }
        >
          {acting ? 'Checking' : 'Check again'}
        </Button>
      )}
      <ErrorLine>{error}</ErrorLine>
    </div>
  );
}
