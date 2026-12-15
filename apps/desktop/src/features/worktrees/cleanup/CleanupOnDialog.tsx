import type { StaleWorktree, SweepPreview } from '@mesa/core';
import { counted, formatBytes } from '@mesa/core/browser';
import { CircleHelp, Folder, GitBranch, Pin } from 'lucide-react';
import { useEffect, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { Muted } from '@/components/Muted';
import { ReadingBar } from '@/components/ReadingBar';
import { useToast } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { useCall } from '@/lib/useCommand';
import { cn } from '@/lib/utils';
import { bytesOf } from '../review/useReview';

/**
 * What turning on "Remove finished worktrees by itself" after `days` removes now, by project, each
 * with Pin and keep, which pins at once. Nothing is turned on before it has been read.
 */
export function CleanupOnDialog(props: {
  days: number;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { days } = props;
  const call = useCall();
  const toast = useToast();
  const [found, setFound] = useState<SweepPreview>();
  const [error, setError] = useState<string>();
  const [pinned, setPinned] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    let shown = true;
    void call('worktrees.previewSweep', { after: days }).then((reply) => {
      if (!shown) return;
      if (reply.ok) setFound(reply.data);
      else setError(reply.error.message);
    });
    return () => {
      shown = false;
    };
  }, [call, days]);
  const toggle = async (project: string, path: string) => {
    const pin = !pinned.has(path);
    const done = await call('worktrees.pin', { project, path, pinned: pin });
    if (!done.ok) return toast(done.error.message);
    setPinned((last) => {
      const next = new Set(last);
      if (pin) next.add(path);
      else next.delete(path);
      return next;
    });
  };
  const projects = (found?.projects ?? []).filter((each) => each.rows.length > 0);
  const going = projects.flatMap((each) => each.rows).filter((row) => !pinned.has(row.path));
  const unknown = (found?.projects ?? []).reduce((sum, each) => sum + each.unknown, 0);
  const unread = found?.errors ?? [];
  return (
    <ActionDialog
      testId="cleanup-on"
      list={projects.length > 0}
      title={`Remove finished worktrees after ${counted(days, 'day')}?`}
      description={
        found === undefined
          ? 'Looking for what it would remove now.'
          : going.length > 0
            ? `Mesa removes ${going.length === 1 ? 'this one' : `these ${going.length}`} within the hour, with merged branches and ignored files, and later ones as they finish.`
            : 'Nothing would go now. Mesa removes later ones, with merged branches and ignored files, as they finish.'
      }
      note={going.length > 0 && `Frees ${formatBytes(bytesOf(going))} now`}
      submit={{
        label: 'Turn on',
        testId: 'cleanup-on-confirm',
        disabled: found === undefined || props.busy,
      }}
      onSubmit={props.onConfirm}
      onCancel={props.onCancel}
    >
      {found === undefined && !error && <ReadingBar label="Looking for finished worktrees" />}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {projects.map(({ project, rows }) => {
        const go = rows.filter((row) => !pinned.has(row.path));
        return (
          <section key={project} aria-label={project} className="space-y-2">
            <h3 className="flex items-center gap-2 text-sm font-medium">
              <Folder aria-hidden className="size-4 text-muted-foreground" />
              {project}
              <span className="ml-auto text-xs font-normal text-muted-foreground tabular-nums">
                {go.length < rows.length ? `${go.length} of ${rows.length}` : rows.length},{' '}
                {formatBytes(bytesOf(go))}
              </span>
            </h3>
            <ul className="overflow-hidden rounded-md border bg-card">
              {rows.map((row) => (
                <Row
                  key={row.path}
                  row={row}
                  pinned={pinned.has(row.path)}
                  onPin={() => void toggle(project, row.path)}
                />
              ))}
            </ul>
          </section>
        );
      })}
      {unknown + unread.length > 0 && (
        <Muted size="xs" className="flex items-center gap-1.5">
          <CircleHelp aria-hidden className="size-3.5 shrink-0" />
          {[
            ...(unknown > 0 ? [`${counted(unknown, 'worktree')} could not be read and stays`] : []),
            ...unread.map((each) => `${each.project} could not be read: ${each.message}`),
          ].join('. ')}
        </Muted>
      )}
    </ActionDialog>
  );
}

function Row(props: { row: StaleWorktree; pinned: boolean; onPin: () => void }) {
  const { row, pinned } = props;
  return (
    <li
      data-testid="cleanup-row"
      className={cn(
        'flex items-center gap-3 border-b px-4 py-2 last:border-b-0',
        pinned && 'bg-accent/40',
      )}
    >
      <span
        className="flex min-w-0 flex-1 items-center gap-1.5 font-mono text-[13px]"
        title={row.path}
      >
        <GitBranch aria-hidden className="size-3.5 shrink-0" />
        <span className="truncate">{row.branch}</span>
      </span>
      <span className="text-xs text-muted-foreground">
        {pinned
          ? 'stays'
          : `${Math.floor((Date.now() - Date.parse(row.lastActivity)) / 86_400_000)}d`}
      </span>
      <span
        className={cn(
          'w-18 text-right text-sm tabular-nums',
          pinned && 'text-muted-foreground line-through',
        )}
      >
        {row.sizeBytes === null ? 'unknown' : formatBytes(row.sizeBytes)}
      </span>
      <Button
        type="button"
        variant={pinned ? 'secondary' : 'outline'}
        size="xs"
        className="w-26"
        aria-pressed={pinned}
        aria-label={`Pin and keep ${row.branch}`}
        onClick={props.onPin}
      >
        <Pin aria-hidden className={cn(pinned && 'fill-current')} />
        {pinned ? 'Pinned' : 'Pin and keep'}
      </Button>
    </li>
  );
}
