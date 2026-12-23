import type { GitChange } from '@mesa/core';
import { ChevronDown, ChevronRight, Folder, Minus, Plus, Undo2 } from 'lucide-react';
import { CountPill } from '@/components/figures/CountPill';
import { TreeFolderRow } from '@/components/lists/TreeFolderRow';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { useToggleSet } from '@/lib/useToggleSet';
import { cn } from '@/lib/utils';
import {
  byFolder,
  type GitEntry,
  type GitSection,
  type GitSelection,
  glyph,
  isSelected,
  nameOf,
} from './gitChanges';

type IndexAction = (action: 'stage' | 'unstage', paths: string[]) => void;
type DiscardAction = (change: GitChange) => void;

/** A row's hover button: shown on hover or keyboard focus. */
const ROW_ACTION =
  'rounded p-1 text-muted-foreground opacity-0 hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100';

/**
 * The Staged and Changes sections, each folded by folder, with per-row and whole-section staging,
 * and Discard changes on each row (its button and right-click menu).
 */
export function GitChangeList(props: {
  sections: GitSection[];
  /** The profile's file tree text size in px. */
  fontSize: number;
  selected?: GitSelection;
  acting: boolean;
  onSelect: (entry: GitEntry) => void;
  onIndex: IndexAction;
  onDiscard: DiscardAction;
}) {
  const [closed, toggle] = useToggleSet();
  return props.sections.map((section) => (
    <div key={section.title}>
      <div className="flex items-center gap-2 px-3 py-2 text-sm font-medium">
        <Disclosure open={!closed.has(section.title)} onToggle={() => toggle(section.title)}>
          {section.title}
          <CountPill count={section.entries.length} />
        </Disclosure>
        <button
          type="button"
          className="ml-auto text-xs font-normal text-muted-foreground hover:text-foreground disabled:opacity-50"
          disabled={props.acting}
          onClick={() =>
            props.onIndex(
              section.action,
              section.entries.map((entry) => entry.change.path),
            )
          }
        >
          {section.action === 'stage' ? 'Stage all' : 'Unstage all'}
        </button>
      </div>
      {!closed.has(section.title) &&
        byFolder(section.entries).map(([folder, entries]) => {
          const key = `${section.title}:${folder}`;
          return (
            <div key={key} style={{ fontSize: props.fontSize }}>
              {folder && (
                <TreeFolderRow
                  name={folder}
                  expanded={!closed.has(key)}
                  indent={16}
                  icon={{ open: Folder, closed: Folder }}
                  trailing={entries.length}
                  className="py-1 pr-4 text-muted-foreground hover:text-foreground"
                  onClick={() => toggle(key)}
                />
              )}
              {!closed.has(key) &&
                entries.map((entry) => (
                  <ChangeRow
                    key={entry.change.path}
                    entry={entry}
                    nested={Boolean(folder)}
                    active={isSelected(entry, props.selected)}
                    acting={props.acting}
                    onSelect={props.onSelect}
                    onIndex={props.onIndex}
                    onDiscard={props.onDiscard}
                  />
                ))}
            </div>
          );
        })}
    </div>
  ));
}

/** A chevron button that folds what follows it. */
function Disclosure(props: {
  open: boolean;
  onToggle: () => void;
  className?: string;
  children: React.ReactNode;
}) {
  const Chevron = props.open ? ChevronDown : ChevronRight;
  return (
    <button
      type="button"
      aria-expanded={props.open}
      className={cn(
        'flex items-center gap-2 text-muted-foreground hover:text-foreground',
        props.className,
      )}
      onClick={props.onToggle}
    >
      <Chevron aria-hidden className="size-4" />
      {props.children}
    </button>
  );
}

/**
 * One changed file: its status glyph and name, hover buttons to discard and to stage or unstage
 * it, and Discard changes on right-click. A conflicted file has no discard: Resolve with AI owns it.
 */
function ChangeRow(props: {
  entry: GitEntry;
  nested: boolean;
  active: boolean;
  acting: boolean;
  onSelect: (entry: GitEntry) => void;
  onIndex: IndexAction;
  onDiscard: DiscardAction;
}) {
  const { change, staged } = props.entry;
  const [sign, tone] = glyph(props.entry.code);
  const verb = staged ? 'Unstage' : 'Stage';
  const discardable = !change.conflicted;
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          className={cn(
            'group flex items-center gap-1 pr-2 hover:bg-accent/50',
            props.active && 'bg-accent',
          )}
        >
          <button
            type="button"
            aria-current={props.active || undefined}
            className={cn(
              'flex min-w-0 flex-1 items-center gap-3 py-1.5 text-left',
              props.nested ? 'pl-9' : 'pl-5',
            )}
            title={
              change.conflicted
                ? `${change.path} (conflicted)`
                : change.oldPath
                  ? `${change.oldPath} -> ${change.path}`
                  : change.path
            }
            onClick={() => props.onSelect(props.entry)}
          >
            <span className={cn('w-3 shrink-0 font-mono', tone)}>{sign}</span>
            <span className="truncate">{nameOf(change.path)}</span>
            {change.conflicted && (
              <span className="ml-auto shrink-0 text-xs text-state-failed">Conflicted</span>
            )}
          </button>
          {discardable && (
            <button
              type="button"
              aria-label={`Discard changes ${change.path}`}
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
            aria-label={`${verb} ${change.path}`}
            title={verb}
            disabled={props.acting}
            className={ROW_ACTION}
            onClick={() => props.onIndex(staged ? 'unstage' : 'stage', [change.path])}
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
