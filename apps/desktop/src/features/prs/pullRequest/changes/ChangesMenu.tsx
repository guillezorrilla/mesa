import type { PrDetail, PrSince } from '@mesa/core';
import { counted, relativeAgo } from '@mesa/core/browser';
import { ChevronDown } from 'lucide-react';
import { ChoiceMenuItem } from '@/components/controls/ChoiceMenuItem';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useNow } from '@/lib/time/useNow';
import type { ChangesView } from './usePrChanges';

const NAMES: Record<ChangesView, string> = {
  all: 'All changes',
  since: 'New since your review',
};

/** "2 files, 2 commits by Sam Reyes, 3h ago". Git's count of the commits, once `since` has it. */
function newWords(pr: PrDetail, now: number, fresh?: number, since?: PrSince | null) {
  const commits = since?.commits ?? pr.since.commits;
  const { pushed } = pr.since;
  return [
    ...(fresh === undefined ? [] : [counted(fresh, 'file')]),
    `${commits ? counted(commits, 'commit') : 'a changed branch'} by ${pr.author}`,
    ...(pushed ? [relativeAgo(pushed, now)] : []),
  ].join(', ');
}

/** Which changes the diff has, on a button that opens the choice, each with what it shows. */
export function ChangesMenu(props: {
  pr: PrDetail;
  view: ChangesView;
  onView: (view: ChangesView) => void;
  /** How many files are new; not known until they are read. */
  fresh?: number;
  since?: PrSince | null;
  /** What is new could not be read. */
  failed: boolean;
}) {
  const { pr, view, fresh } = props;
  const now = useNow();
  const all = pr.files.length;
  const shown = view === 'all' ? all : fresh;
  const unread = props.failed && fresh === undefined;
  const says: Record<ChangesView, string> = {
    all: `Everything in this pull request, ${counted(all, 'file')}`,
    since: unread ? 'Could not be read' : newWords(pr, now, fresh, props.since),
  };
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button size="sm" variant="outline" className="min-w-0 shrink" data-testid="which-changes">
          <span className="truncate">{NAMES[view]}</span>{' '}
          {shown !== undefined && (
            <span className="font-normal text-muted-foreground tabular-nums">
              {counted(shown, 'file')}
            </span>
          )}
          <ChevronDown aria-hidden className="text-muted-foreground" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-80">
        {(['all', 'since'] as const).map((each) => (
          <ChoiceMenuItem key={each} checked={view === each} onSelect={() => props.onView(each)}>
            <span className="grid min-w-0 gap-0.5 py-0.5">
              <span className="font-medium">{NAMES[each]}</span>
              <span className="text-muted-foreground text-xs tabular-nums">{says[each]}</span>
            </span>
          </ChoiceMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
