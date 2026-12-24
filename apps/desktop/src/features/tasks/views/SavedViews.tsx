import type { ProjectRow, ProviderId } from '@mesa/core';
import { Bookmark, Check, ChevronDown, Plus } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { ManageViewsDialog } from '@/features/tickets/ManageViewsDialog';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKER_IDS, TRACKERS } from '@/features/tickets/tracker/trackers';
import type { CommandState } from '@/lib/calls/useCommand';
import type { ListedView } from '@/lib/client/sources/tickets';
import type { TasksFilter } from '../scope/useTasksFilter';
import { ViewActions } from './ViewActions';

/**
 * The profile's saved views (CONTEXT.md, Ticket view): picking one lists it in place of a scope, New
 * view makes one in any tracker, and Manage renames, removes and says which projects follow each.
 */
export function SavedViews(props: {
  filter: TasksFilter;
  views: CommandState<ListedView[]>;
  projects: readonly ProjectRow[];
}) {
  const { filter, views } = props;
  const [dialog, setDialog] = useState<'manage' | ProviderId>();
  const saved = views.data ?? [];
  const making = dialog === 'manage' ? undefined : dialog;
  const Make = making && TRACKERS[making].Follow;
  const refresh = () => void views.refresh();
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="outline" size="sm" className="max-w-64" data-testid="saved-views">
            <Bookmark aria-hidden className="text-muted-foreground" />
            <span className="truncate">{filter.view ?? 'Saved views'}</span>
            <ChevronDown aria-hidden className="text-muted-foreground" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          className="max-h-(--radix-dropdown-menu-content-available-height) w-72 overflow-y-auto"
        >
          <DropdownMenuItem
            role="menuitemradio"
            aria-checked={!filter.view}
            onSelect={filter.leaveView}
          >
            All open tickets
            {!filter.view && <Check aria-hidden className="ml-auto size-4 text-primary" />}
          </DropdownMenuItem>
          {saved.map((view) => (
            <DropdownMenuItem
              key={view.name}
              role="menuitemradio"
              aria-checked={view.name === filter.view}
              title={view.describe}
              onSelect={() => filter.pickView(view.name, view.provider)}
            >
              <TrackerIcon tracker={view.provider} className="size-3.5 shrink-0" />
              <span className="grid min-w-0">
                <span className="truncate">{view.name}</span>
                <span className="truncate text-muted-foreground text-xs">{view.describe}</span>
              </span>
              {view.name === filter.view && (
                <Check aria-hidden className="ml-auto size-4 shrink-0 text-primary" />
              )}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <Plus aria-hidden className="size-4" /> New view
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              {TRACKER_IDS.map((tracker) => (
                <DropdownMenuItem key={tracker} onSelect={() => setDialog(tracker)}>
                  <TrackerIcon tracker={tracker} /> {TRACKERS[tracker].short}
                </DropdownMenuItem>
              ))}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          {saved.length > 0 && (
            <DropdownMenuItem onSelect={() => setDialog('manage')}>Manage views</DropdownMenuItem>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      {making && Make && (
        <Make
          following={[]}
          onFollowed={(name) => {
            setDialog(undefined);
            filter.pickView(name, making);
            refresh();
          }}
          onCancel={() => setDialog(undefined)}
        />
      )}
      {dialog === 'manage' && (
        <ManageViewsDialog
          views={saved}
          onChanged={refresh}
          onRenamed={(from, to) => {
            const view = saved.find((each) => each.name === from);
            if (view && filter.view === from) filter.pickView(to, view.provider);
          }}
          onClose={() => setDialog(undefined)}
          action={(view) => (
            <ViewActions
              view={view}
              projects={props.projects}
              onChanged={refresh}
              onRemoved={() => {
                if (filter.view === view.name) filter.leaveView();
                refresh();
              }}
            />
          )}
        />
      )}
    </>
  );
}
