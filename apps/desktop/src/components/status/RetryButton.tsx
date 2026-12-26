import { RotateCw } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../ui/button';

/** Try again; its arrow turns until what `onRetry` returns is done. */
export function RetryButton({ onRetry }: { onRetry: () => unknown }) {
  const [busy, setBusy] = useState(false);
  const again = async () => {
    if (busy) return;
    setBusy(true);
    try {
      await onRetry();
    } finally {
      setBusy(false);
    }
  };
  return (
    // Not disabled meanwhile: it would drop the focus.
    <Button type="button" size="sm" variant="outline" aria-busy={busy} onClick={() => void again()}>
      <RotateCw aria-hidden className={busy ? 'animate-spin' : undefined} /> Try again
    </Button>
  );
}
