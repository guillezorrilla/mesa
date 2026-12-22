import type { ManagedRow } from '@mesa/core';
import { Muted } from '@/components/Muted';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useCommand } from '@/lib/useCommand';
import { NewShareDialog } from './NewShareDialog';
import { SharedDialog } from './SharedDialog';

/**
 * Share on a session: what would leave this Mac and where to, or, once it is shared, its link with
 * Update and Stop sharing. `off` is why it may not be shared; a share made before still opens.
 */
export function ShareDialog(props: {
  row: ManagedRow;
  off?: string;
  /** After a share is made, updated or removed, so the board shows its mark. */
  onChanged: () => void;
  onClose: () => void;
}) {
  const { row, off } = props;
  const shares = useCommand('share.list');
  const share = shares.data?.find((entry) => entry.session === row.id && !entry.ended);
  const changed = async () => {
    await shares.refreshEverywhere();
    props.onChanged();
  };
  if (share)
    return (
      <SharedDialog
        key={share.id}
        share={share}
        off={off}
        onChanged={changed}
        onClose={props.onClose}
      />
    );
  if (shares.data && !off)
    return <NewShareDialog row={row} onShared={changed} onClose={props.onClose} />;
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent data-testid="share-dialog" className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Share session</DialogTitle>
          <DialogDescription>A read-only copy of this session, by link.</DialogDescription>
        </DialogHeader>
        {shares.data ? (
          <p role="alert" className="text-sm">
            {off}
          </p>
        ) : shares.error ? (
          <p role="alert" className="text-sm text-destructive">
            {shares.error.message}
          </p>
        ) : (
          <Muted role="status">Reading your shares...</Muted>
        )}
      </DialogContent>
    </Dialog>
  );
}
