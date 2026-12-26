import type { MergeMethod } from '@mesa/core';
import { MERGE_LABELS } from '@mesa/core/browser';
import { Clock } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';

/** GitHub auto-merge is on: the method it will merge with, and Cancel auto-merge to turn it off. */
export function AutoMergeLine(props: { method: MergeMethod; onCancel: () => Promise<void> }) {
  const { acting, act } = useAct();
  const cancel = () =>
    act(async () => {
      await props.onCancel();
      return undefined;
    });
  return (
    <div
      data-testid="auto-merge-on"
      className="flex min-h-10 shrink-0 items-center justify-between gap-2 border-b px-4 py-1"
    >
      <span className="inline-flex items-center gap-2.5 text-sm">
        <Clock aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        Merges when checks pass ({MERGE_LABELS[props.method]})
      </span>
      <Button
        size="xs"
        variant="outline"
        data-testid="cancel-auto-merge"
        disabled={acting}
        onClick={() => void cancel()}
      >
        Cancel auto-merge
      </Button>
    </div>
  );
}
