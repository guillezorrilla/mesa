import { ChevronDown, ChevronRight } from 'lucide-react';
import { CountPill } from '@/components/figures/CountPill';
import { FoundFileLabel } from '../quick/FoundFileLabel';

/** A file that holds what was searched for, over its lines, which it folds. */
export function SearchFileRow(props: {
  path: string;
  count: number;
  open: boolean;
  /** The one row Tab stops at. */
  tabStop: boolean;
  onToggle: () => void;
}) {
  const { path, open } = props;
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <button
      type="button"
      role="treeitem"
      aria-level={1}
      aria-expanded={open}
      data-file-row={path}
      tabIndex={props.tabStop ? 0 : -1}
      title={path}
      className="flex w-full items-center gap-1.5 rounded-md px-1.5 py-1 text-left hover:bg-accent/60 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
      onClick={props.onToggle}
      onKeyDown={(event) => {
        if (event.key === (open ? 'ArrowLeft' : 'ArrowRight')) props.onToggle();
      }}
    >
      <Chevron aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
      <FoundFileLabel file={{ path, ranges: [] }} />
      <CountPill
        count={props.count}
        className="ml-auto shrink-0 bg-muted text-muted-foreground tabular-nums"
      />
    </button>
  );
}
