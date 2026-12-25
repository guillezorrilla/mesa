import type { GitChange } from '@mesa/core';
import { Minus, Plus, Undo2 } from 'lucide-react';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { cn } from '@/lib/utils';
import type { DiffFile } from '../diff/diffFiles';
import { ChangedFileFace } from '../diff/fileList/ChangedFileFace';
import { treeRow } from '../diff/fileList/treeKeys';
import type { GitEntry } from './gitChanges';

/** What the rows of the changes do. */
export type ChangeActions = {
  acting: boolean;
  onShow: (key: string) => void;
  onIndex: (action: 'stage' | 'unstage', paths: string[]) => void;
  onDiscard: (change: GitChange) => void;
};

/** A row's hover button: shown on hover or keyboard focus. */
const ROW_ACTION =
  'hidden rounded p-1 text-muted-foreground hover:text-foreground focus-visible:block group-focus-within:block group-hover:block';

const titleOf = ({ path, oldPath, conflicted }: GitChange) =>
  conflicted ? `${path} (conflicted)` : oldPath ? `${oldPath} -> ${path}` : path;

/**
 * One changed file: a click shows its diff, hover buttons discard and stage or unstage it, and
 * Discard changes is on right-click. A conflicted file has no discard: Resolve with AI owns it.
 */
export function ChangeRow(
  props: ChangeActions & {
    entry: GitEntry;
    /** Its lines, once read. */
    file: DiffFile | undefined;
    /** Its left padding in px, in a tree; none: flat, with its folder. */
    indent?: number;
    current: boolean;
  },
) {
  const { change, staged, key, path } = props.entry;
  const { file } = props;
  const verb = staged ? 'Unstage' : 'Stage';
  const discardable = !change.conflicted;
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          className={cn(
            'group flex items-center gap-0.5 pr-2 hover:bg-accent/50',
            props.current && 'bg-picked hover:bg-picked',
          )}
        >
          <button
            type="button"
            aria-current={props.current || undefined}
            className="flex min-w-0 flex-1 items-center gap-2 py-1 text-left"
            style={{ paddingLeft: props.indent ?? 12 }}
            title={titleOf(change)}
            onClick={() => props.onShow(key)}
            {...treeRow(key)}
          >
            <ChangedFileFace
              file={file ?? { path, status: 'M', added: 0, removed: 0 }}
              withFolder={props.indent === undefined}
            />
          </button>
          {discardable && (
            <button
              type="button"
              aria-label={`Discard changes ${path}`}
              title="Discard changes"
              disabled={props.acting}
              className={ROW_ACTION}
              onClick={() => props.onDiscard(change)}
            >
              <Undo2 aria-hidden className="size-3.5" />
            </button>
          )}
          <button
            type="button"
            aria-label={`${verb} ${path}`}
            title={verb}
            disabled={props.acting}
            className={ROW_ACTION}
            onClick={() => props.onIndex(staged ? 'unstage' : 'stage', [path])}
          >
            {staged ? (
              <Minus aria-hidden className="size-3.5" />
            ) : (
              <Plus aria-hidden className="size-3.5" />
            )}
          </button>
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem
          variant="destructive"
          disabled={props.acting || !discardable}
          onSelect={() => props.onDiscard(change)}
        >
          <Undo2 aria-hidden />
          Discard changes
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}
