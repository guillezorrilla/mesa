import type { ShareRow } from '@mesa/core';
import { Copy, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { RetryAlert } from '@/components/status/RetryAlert';
import { said } from '@/components/status/Toast';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { StopSharingDialog } from '@/features/sessions/share/StopSharingDialog';
import { day, notInBrowser, shareError, until } from '@/features/sessions/share/shareWords';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { useMatches } from '../useMatches';

/** A share whose link ends within this many ms stands out. */
const SOON = 3 * 86_400_000;

/** Every share of this profile: its link to copy again, and Stop sharing. */
export function SharesTable() {
  const now = useNow();
  const shares = useCommand('share.list');
  const call = useCall();
  const { clipboard } = usePlatform();
  const { acting, act } = useAct();
  const matches = useMatches('Shared sessions API requests links stop sharing remove expires');
  const [stopping, setStopping] = useState<ShareRow>();
  const copy = (share: ShareRow) =>
    act(async () => {
      const link = await call('share.link', { share: share.id });
      if (!link.ok) return { text: shareError(link.error), tone: 'alert' };
      await clipboard.write(link.data.url);
      return said(['Copied the link.', notInBrowser(share)].filter(Boolean).join(' '));
    });
  const stop = (share: ShareRow) =>
    act(async () => {
      const removed = await call('share.remove', { share: share.id });
      await shares.refreshEverywhere();
      return removed.ok ? undefined : { text: shareError(removed.error), tone: 'alert' };
    });
  return (
    <div data-setting-row hidden={!matches} data-testid="shares" className="px-4 py-3">
      {!shares.data ? (
        shares.error ? (
          <RetryAlert
            title="Your shares could not be read"
            message={shares.error.message}
            onRetry={shares.refresh}
          />
        ) : (
          <Working>Reading your shares</Working>
        )
      ) : shares.data.length === 0 ? (
        <Muted>No sessions or API requests are shared.</Muted>
      ) : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Shared item</TableHead>
              <TableHead>Shared</TableHead>
              <TableHead>Expires</TableHead>
              <TableHead>Store</TableHead>
              <TableHead>
                <span className="sr-only">Actions</span>
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {shares.data.map((share) => {
              const title =
                share.kind === 'apiRequest'
                  ? `API request · ${share.id.slice(0, 8)}`
                  : (share.title ?? `Session ${share.session}, removed`);
              return (
                <TableRow
                  key={share.id}
                  data-testid="share-row"
                  className={cn(share.ended && 'text-muted-foreground')}
                >
                  <TableCell className="max-w-64 whitespace-normal">
                    <p className="truncate" title={title}>
                      {title}
                    </p>
                    <Muted size="xs">{share.project}</Muted>
                  </TableCell>
                  <TableCell title={new Date(share.at).toLocaleString()}>{day(share.at)}</TableCell>
                  <TableCell
                    title={new Date(share.expiresAt).toLocaleString()}
                    className={cn(
                      !share.ended &&
                        Date.parse(share.expiresAt) - now < SOON &&
                        'text-state-waiting',
                    )}
                  >
                    {share.ended ? 'Expired' : until(share.expiresAt, now)}
                  </TableCell>
                  <TableCell className="text-muted-foreground" title={share.store}>
                    {share.own ? 'Own bucket' : share.ownServer ? 'Own server' : 'Mesa'}
                  </TableCell>
                  <TableCell>
                    <div className="flex items-center justify-end gap-1">
                      {share.ended ? (
                        <IconButton
                          label={`Delete the expired share of ${title}`}
                          icon={Trash2}
                          disabled={acting}
                          onClick={() => void stop(share)}
                        />
                      ) : (
                        <>
                          <IconButton
                            label={`Copy the link of ${title}`}
                            icon={Copy}
                            disabled={acting}
                            onClick={() => void copy(share)}
                          />
                          <Button
                            size="sm"
                            variant="ghost"
                            className="text-destructive hover:text-destructive"
                            aria-label={`Stop sharing ${title}`}
                            disabled={acting}
                            onClick={() => setStopping(share)}
                          >
                            Stop sharing
                          </Button>
                        </>
                      )}
                    </div>
                  </TableCell>
                </TableRow>
              );
            })}
          </TableBody>
        </Table>
      )}
      {stopping && (
        <StopSharingDialog
          onStop={() => void stop(stopping)}
          onCancel={() => setStopping(undefined)}
        />
      )}
    </div>
  );
}
