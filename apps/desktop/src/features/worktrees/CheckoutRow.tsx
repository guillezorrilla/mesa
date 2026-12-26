import type { WorktreeAction, WorktreeDetails, WorktreeRow } from '@mesa/core';
import { branchLabel, formatBytes, timeAgo, worktreeName } from '@mesa/core/browser';
import { Folder, FolderGit2, PinOff, Play, RefreshCw, Trash2 } from 'lucide-react';
import { Spinner } from '@/components/status/Spinner';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { RowAction } from './RowAction';
import { statusOf } from './worktreeStatus';

/** A checkout as its row shows it: the worktree and what is in it. */
export type Checkout = WorktreeRow & WorktreeDetails;

/** The columns the list's heading and its rows share. */
export const CHECKOUT_COLUMNS =
  'grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_4.5rem_4.5rem_6.5rem] items-center gap-3 px-3';

/**
 * One checkout's row: with a session in it, a click opens that session and there is no
 * New session; otherwise a click, or the play action, starts one. A linked worktree adds Recycle and
 * Remove (Unpin too when no cleanup may remove it), its commits ahead of the default branch, and
 * its age; its size on disk once measured. The actions show on hover or focus.
 */
export function CheckoutRow(props: {
  tree: Checkout;
  exists: boolean;
  disabled: boolean;
  applying?: WorktreeAction;
  onSession: (id: string) => void;
  onNewSession: () => void;
  onRecycle: () => void;
  onRemove: () => void;
  onUnpin: () => void;
}) {
  const now = useNow();
  const { tree } = props;
  const held = tree.holders[0];
  const name = worktreeName(tree);
  const branch = branchLabel(tree);
  const Icon = tree.main ? Folder : FolderGit2;
  const open = props.applying
    ? undefined
    : held
      ? () => props.onSession(held.id)
      : props.exists
        ? props.onNewSession
        : undefined;
  const status = (
    <>
      {props.applying && <Spinner className="size-3" />}
      <span className="truncate">{statusOf(tree, props.applying)}</span>
    </>
  );
  const statusClass = cn(
    'flex min-w-0 items-center gap-1 text-left text-muted-foreground',
    held?.state === 'working' && 'text-state-working',
    held?.state.startsWith('waiting') && 'text-state-waiting',
  );
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the row's own buttons carry its actions; a click is a shortcut
    // biome-ignore lint/a11y/useKeyWithClickEvents: as above
    <div
      data-testid="worktree-row"
      data-held={held ? 'true' : undefined}
      onClick={open}
      className={cn(
        CHECKOUT_COLUMNS,
        'group h-10 text-xs',
        open && 'cursor-pointer hover:bg-accent/40',
        props.applying && 'opacity-60',
      )}
    >
      <span className="flex min-w-0 items-center gap-1.5">
        <Icon aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="truncate font-mono" title={tree.path}>
          {name}
        </span>
        {branch !== name && (
          <span className="truncate font-mono text-muted-foreground">{branch}</span>
        )}
        {!tree.main && (tree.ahead ?? 0) > 0 && (
          <span
            className="shrink-0 text-[11px] text-muted-foreground"
            title="Commits the default branch does not have"
          >
            +{tree.ahead}
          </span>
        )}
      </span>
      {held && open ? (
        // Its click is the row's, which it bubbles to; as a button the keyboard reaches it.
        <button
          type="button"
          data-testid="worktree-status"
          className={cn(
            statusClass,
            'rounded-sm hover:underline focus-visible:outline-2 focus-visible:outline-ring',
          )}
        >
          {status}
        </button>
      ) : (
        <span data-testid="worktree-status" className={statusClass}>
          {status}
        </span>
      )}
      <span className="text-muted-foreground tabular-nums">
        {tree.createdAt && timeAgo(tree.createdAt, now)}
      </span>
      <span className="text-muted-foreground tabular-nums">
        {typeof tree.sizeBytes === 'number' && (
          <span data-testid="worktree-size">{formatBytes(tree.sizeBytes)}</span>
        )}
      </span>
      {!props.applying && (
        <span className="flex justify-end gap-0.5 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100">
          {!held && (
            <RowAction
              label={`New session in ${name}`}
              disabled={!props.exists || props.disabled}
              onClick={props.onNewSession}
            >
              <Play aria-hidden />
            </RowAction>
          )}
          {!tree.main && (
            <>
              {tree.pinned && (
                <RowAction
                  label={`Unpin ${name}`}
                  disabled={props.disabled}
                  onClick={props.onUnpin}
                >
                  <PinOff aria-hidden />
                </RowAction>
              )}
              <RowAction
                label={`Recycle ${name}`}
                disabled={props.disabled}
                onClick={props.onRecycle}
              >
                <RefreshCw aria-hidden />
              </RowAction>
              <RowAction
                label={`Remove ${name}`}
                disabled={props.disabled}
                onClick={props.onRemove}
              >
                <Trash2 aria-hidden />
              </RowAction>
            </>
          )}
        </span>
      )}
    </div>
  );
}
