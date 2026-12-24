import { TriangleAlert } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { FileTab } from '../tabs/tab';

/** Over a file that changed on disk under unsaved edits, or is gone: nothing is lost by itself. */
export function ConflictBanner(props: {
  tab: FileTab;
  onCompare: () => void;
  onReload: () => void;
  onKeep: () => void;
  onClose: () => void;
}) {
  const { conflict, view } = props.tab;
  if (!conflict) return null;
  return (
    <div
      role="alert"
      data-testid="file-conflict"
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b bg-state-waiting/10 px-3 py-2 text-xs"
    >
      <TriangleAlert aria-hidden className="size-4 shrink-0 text-state-waiting" />
      <p className="min-w-48 flex-1">
        {conflict.disk
          ? 'This file changed on disk while you were editing. It is not saved until you choose.'
          : 'This file is no longer on disk. What you see is the last text of it.'}
      </p>
      <span className="flex gap-1.5">
        {conflict.disk ? (
          <>
            <Button size="xs" variant="outline" onClick={props.onCompare}>
              {view === 'compare' ? 'Back to editing' : 'Compare'}
            </Button>
            <Button size="xs" variant="outline" onClick={props.onReload}>
              Reload
            </Button>
            <Button size="xs" onClick={props.onKeep}>
              Keep mine
            </Button>
          </>
        ) : (
          <>
            <Button size="xs" variant="outline" onClick={props.onClose}>
              Close
            </Button>
            <Button size="xs" onClick={props.onKeep}>
              Put it back
            </Button>
          </>
        )}
      </span>
    </div>
  );
}
