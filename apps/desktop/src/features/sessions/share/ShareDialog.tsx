import type { ManagedRow } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import type { Company } from '@/features/organization/company';
import { useCommand } from '@/lib/calls/useCommand';
import { NewShareDialog } from './NewShareDialog';
import { SharedDialog } from './SharedDialog';
import { companyOnly } from './shareWords';

/**
 * Share on a session: what would leave this Mac and where to, or, once it is shared, its link with
 * Update and Stop sharing. `off` is why it may not be shared; a share made before still opens.
 */
export function ShareDialog(props: {
  row: ManagedRow;
  off?: string;
  /** The company that decides what may be shared, on a Mac that has one. */
  company?: Company;
  /** After a share is made, updated or removed, so the board shows its mark. */
  onChanged: () => void;
  onClose: () => void;
}) {
  const { row, off, company } = props;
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
        company={company}
        off={
          off ??
          (share.audience === 'link' && companyOnly(company)
            ? `${company?.title} now allows only shares for its own people`
            : undefined)
        }
        onChanged={changed}
        onClose={props.onClose}
      />
    );
  if (shares.data && !off)
    return (
      <NewShareDialog row={row} company={company} onShared={changed} onClose={props.onClose} />
    );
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
