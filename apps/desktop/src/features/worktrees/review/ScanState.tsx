import { timeAgo } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Spinner } from '@/components/status/Spinner';
import { useNow } from '@/lib/time/useNow';
import type { Review } from './reviewStore';

/** How far the scan is, or when it ended, with Scan again. */
export function ScanState(props: { review: Review; onScan: () => void }) {
  const now = useNow();
  const { scanning, removing, scannedAt } = props.review;
  if (removing) return null;
  return (
    <span className="ml-auto flex items-center gap-1 text-xs font-normal text-muted-foreground">
      {scanning ? (
        <>
          <Spinner className="size-3.5" />
          {scanning.total > 0 ? `Scanning ${scanning.done} of ${scanning.total}` : 'Scanning'}
        </>
      ) : (
        <>
          {scannedAt ? `Scanned ${timeAgo(scannedAt, now)}` : 'Not scanned'}
          <IconButton label="Scan again" icon={RefreshCw} size="icon-xs" onClick={props.onScan} />
        </>
      )}
    </span>
  );
}
