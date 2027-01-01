import type { TreeRow } from '@mesa/core';
import { recoverable, resumable } from '@mesa/core/browser';
import { Moon, RotateCcw } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { OpenDialog } from '../dialogs/SessionDialogs';

/**
 * What the selected session shows in place of its terminal when it has none: Wake while it sleeps,
 * Restore or Dismiss once its terminal ended, or why it is missing.
 */
export function SessionRecovery({
  row,
  loaded,
  acting,
  onResume,
  onWake,
  onDialog,
}: {
  row?: TreeRow;
  /** It was looked for since it was opened, so a missing row is unavailable, not loading. */
  loaded: boolean;
  acting: boolean;
  onResume: (id: string) => void;
  onWake: (id: string) => void;
  onDialog: (dialog: OpenDialog) => void;
}) {
  if (row?.managed && row.sleeping)
    return (
      <div
        data-testid="session-asleep"
        className="m-4 flex flex-wrap items-center gap-3 rounded-lg border bg-card p-4 text-sm"
      >
        <p className="flex-1">
          {row.sleeping.closed
            ? 'This chat is closed. Open it again, or write to it, to go on where it stopped.'
            : 'This session is asleep: its agent quit to save memory. It is waking, and its conversation reopens here.'}
        </p>
        <Button disabled={acting} onClick={() => onWake(row.id)}>
          {row.sleeping.closed ? (
            'Open again'
          ) : (
            <>
              <Moon aria-hidden /> Wake
            </>
          )}
        </Button>
      </div>
    );
  return row && recoverable(row) ? (
    <div
      data-testid="session-recovery"
      className="m-4 flex flex-wrap items-center gap-3 rounded-lg border bg-card p-4 text-sm"
    >
      <p className="flex-1">This session's terminal ended. Its record and logs remain available.</p>
      {resumable(row) && (
        <Button disabled={acting} onClick={() => onResume(row.id)}>
          <RotateCcw aria-hidden /> Restore
        </Button>
      )}
      <Button
        variant="outline"
        disabled={acting}
        onClick={() => onDialog({ kind: 'archive', rows: [row] })}
      >
        Dismiss
      </Button>
    </div>
  ) : (
    !row && (
      <Muted className="p-4">
        {loaded ? 'Session unavailable. Open Sessions to choose another.' : 'Loading session...'}
      </Muted>
    )
  );
}
