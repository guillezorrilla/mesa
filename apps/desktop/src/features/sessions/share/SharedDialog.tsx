import type { ShareRow } from '@mesa/core';
import { counted, formatBytes } from '@mesa/core/browser';
import { Check, Copy, RefreshCw, Trash2 } from 'lucide-react';
import { useState } from 'react';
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
import { useCopied } from '@/lib/bridge/useCopied';
import { useNow } from '@/lib/time/useNow';
import { CrewPreview } from './CrewPreview';
import { StopSharingDialog } from './StopSharingDialog';
import { day, notInBrowser, readers, until } from './shareWords';
import { useMadeShare } from './useMadeShare';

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
  const { copied, copy } = useCopied();
  const [stopping, setStopping] = useState(false);
  const { link, since, preview, doing, failure, act } = useMadeShare(props);
  return (
    <Dialog open onOpenChange={(open) => !open && !doing && props.onClose()}>
      <DialogContent
        data-testid="shared-dialog"
        size="medium"
        className="grid-cols-[minmax(0,1fr)]"
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          (event.currentTarget as HTMLElement).focus();
        }}
        tabIndex={-1}
      >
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
          <Button data-testid="share-copy" disabled={!link} onClick={() => link && copy(link)}>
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
                  {share.crewCount || preview?.crew
                    ? `Update includes ${counted(preview?.turns ?? 0, 'turn')} in total`
                    : since
                      ? `${counted(since, 'turn')} since you shared`
                      : 'No new turns since you shared'}
                </p>
                <Muted size="xs">The link shows the session as it was then.</Muted>
                {preview?.crew && (
                  <>
                    <p className="mt-2 text-sm">
                      {counted(preview.crew.length, 'crew session')} with conversations, steps,
                      reports{share.diff ? ' and diffs' : ''}.
                    </p>
                    <CrewPreview crew={preview.crew} />
                  </>
                )}
                {preview?.withoutDiff && <Muted size="xs">{preview.withoutDiff}</Muted>}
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
            variant="ghost"
            className="-ml-3 text-destructive hover:text-destructive"
            data-testid="share-stop"
            disabled={Boolean(doing)}
            onClick={() => setStopping(true)}
          >
            <Trash2 aria-hidden /> {doing === 'stop' ? 'Stopping...' : 'Stop sharing'}
          </Button>
          <Button variant="outline" disabled={Boolean(doing)} onClick={props.onClose}>
            Close
          </Button>
        </DialogFooter>
        {stopping && (
          <StopSharingDialog onStop={() => void act('stop')} onCancel={() => setStopping(false)} />
        )}
      </DialogContent>
    </Dialog>
  );
}

const WHEN = { dateStyle: 'medium', timeStyle: 'short' } as const;

function Contains({ share }: { share: ShareRow }) {
  if (share.turns === null || share.files === null) return formatBytes(share.bytes);
  return (
    <>
      {share.crewCount ? `${counted(share.crewCount, 'crew session')}, ` : ''}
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
