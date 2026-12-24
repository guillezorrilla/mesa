import type { ShareRow } from '@mesa/core';
import { counted, formatBytes } from '@mesa/core/browser';
import { Check, Copy, RefreshCw, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Stat } from '@/components/figures/Stat';
import { FactList } from '@/components/lists/FactList';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import type { Company } from '@/features/organization/company';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCall } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { day, notInBrowser, readers, shareError, until } from './shareWords';
import { previewOf } from './useSharePreview';

/** A shared session: its link with Copy, what it holds, Update and Stop sharing. */
export function SharedDialog(props: {
  share: ShareRow;
  company?: Company;
  /** Why this session may not be shared any more: no Update then. */
  off?: string;
  onChanged: () => Promise<void>;
  onClose: () => void;
}) {
  const now = useNow();
  const { share, off } = props;
  const mesaOnly = notInBrowser(share);
  const call = useCall();
  const { clipboard } = usePlatform();
  const [link, setLink] = useState<string>();
  const [copied, setCopied] = useState(false);
  /** Turns the session has now that the copy at the store does not. */
  const [since, setSince] = useState<number>();
  const [doing, setDoing] = useState<'update' | 'stop'>();
  const [failure, setFailure] = useState<string>();
  useEffect(() => {
    let current = true;
    // The link has the share's key: it stays in this dialog.
    void call('share.link', { share: share.id }).then((result) => {
      if (!current) return;
      if (result.ok) setLink(result.data.url);
      else setFailure(shareError(result.error));
    });
    return () => {
      current = false;
    };
  }, [call, share.id]);
  useEffect(() => {
    if (off) return;
    let current = true;
    void call('share.updatePreview', { session: share.session }).then((result) => {
      const now = result.ok ? undefined : previewOf(result.error)?.allTurns;
      if (current && now !== undefined) setSince(Math.max(0, now - (share.allTurns ?? now)));
    });
    return () => {
      current = false;
    };
  }, [call, share, off]);
  const act = async (what: 'update' | 'stop') => {
    setDoing(what);
    setFailure(undefined);
    const done =
      what === 'update'
        ? await call('share.update', { session: share.session })
        : await call('share.remove', { share: share.id });
    if (!done.ok) setFailure(shareError(done.error));
    // A share the store no longer has is dropped by the CLI, so the list is read again either way.
    await props.onChanged();
    setDoing(undefined);
    if (done.ok && what === 'stop') props.onClose();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && !doing && props.onClose()}>
      <DialogContent data-testid="shared-dialog" className="grid-cols-[minmax(0,1fr)] sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Shared session</DialogTitle>
          <DialogDescription>
            {readers(share.audience, props.company)} can read it until {day(share.expiresAt)}.
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-wrap gap-2">
          <p
            data-testid="share-link"
            className="min-w-0 flex-1 truncate rounded-md border bg-muted/40 px-3 py-2 font-mono text-xs leading-5"
          >
            {link ?? '...'}
          </p>
          <Button
            data-testid="share-copy"
            disabled={!link}
            onClick={() => link && void clipboard.write(link).then(() => setCopied(true))}
          >
            {copied ? <Check aria-hidden /> : <Copy aria-hidden />}
            {copied ? 'Copied' : 'Copy link'}
          </Button>
          {mesaOnly && <Muted className="basis-full">{mesaOnly}</Muted>}
        </div>
        {off ? (
          <Muted size="xs">{off}. The link works until you stop sharing.</Muted>
        ) : (
          since !== undefined && (
            <div className="flex items-center gap-3 rounded-lg border px-3 py-2.5">
              <div className="min-w-0 flex-1">
                <p className="text-sm">
                  {since
                    ? `${counted(since, 'turn')} since you shared`
                    : 'No new turns since you shared'}
                </p>
                <Muted size="xs">The link shows the session as it was then.</Muted>
              </div>
              <Button
                variant="outline"
                size="sm"
                data-testid="share-update"
                disabled={Boolean(doing)}
                onClick={() => void act('update')}
              >
                <RefreshCw aria-hidden /> {doing === 'update' ? 'Updating...' : 'Update'}
              </Button>
            </div>
          )
        )}
        <div className="text-sm">
          <FactList
            wide
            facts={[
              ['Shared', new Date(share.at).toLocaleString('en-US', WHEN)],
              ['Contains', <Contains key="contains" share={share} />],
              [
                'Store',
                share.own
                  ? `Your own bucket, ${share.store}`
                  : `${share.ownServer ? share.store : "Mesa's store"}, which cannot read it`,
              ],
              ['Expires', `${day(share.expiresAt)}, ${until(share.expiresAt, now)}`],
            ]}
          />
        </div>
        <ErrorLine data-testid="share-error">{failure}</ErrorLine>
        <DialogFooter className="sm:justify-between">
          <Button
            variant="outline"
            className="text-destructive hover:text-destructive"
            data-testid="share-stop"
            disabled={Boolean(doing)}
            onClick={() => void act('stop')}
          >
            <Trash2 aria-hidden /> {doing === 'stop' ? 'Stopping...' : 'Stop sharing'}
          </Button>
          <Button variant="outline" disabled={Boolean(doing)} onClick={props.onClose}>
            Done
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const WHEN = { dateStyle: 'medium', timeStyle: 'short' } as const;

function Contains({ share }: { share: ShareRow }) {
  if (share.turns === null || share.files === null) return formatBytes(share.bytes);
  return (
    <>
      {counted(share.turns, 'turn')}, {counted(share.files, 'file')}
      {share.files > 0 && (
        <>
          {' '}
          <Stat {...share} />
        </>
      )}
      , {formatBytes(share.bytes)}
    </>
  );
}
