import { Download, MessageSquareText, MoreHorizontal, Plus, Settings2, Upload } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useCommand, useCommandWhen } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { searchQuery, searchScope } from '../explorer/searchQuery';
import { CloudEnvsDialog } from '../setup/CloudEnvsDialog';
import type { CloudLogsView } from '../types';
import { useCloudLogsConfig } from '../useCloudLogsConfig';
import { CloudViewsPanel } from './CloudViewsPanel';
import { SaveViewDialog } from './SaveViewDialog';

export type LibraryProps = {
  view: CloudLogsView;
  recent: readonly CloudLogsView['query'][];
  onView: (view: CloudLogsView) => void;
};

const ROW =
  'group flex w-full min-w-0 items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring';

/**
 * The Query library (CONTEXT.md, Cloud Logs): the saved views, which open in the Explorer,
 * with Add view for the filters shown; the newest Ask conversations; and a menu that edits the envs,
 * and exports and imports the views as YAML.
 */
export function CloudLogsSection(props: LibraryProps) {
  const { views, gcp, refresh, removeView, exportViews, importViews } = useCloudLogsConfig();
  const asks = useCommand('logs.asks');
  const queries = useCommandWhen(Boolean(gcp), 'logs.queries', props.recent).data;
  const run = (query: CloudLogsView['query']) =>
    props.onView({ mode: 'explorer', query: { ...searchScope(props.view.query), ...query } });
  const [adding, setAdding] = useState(false);
  const [editingEnvs, setEditingEnvs] = useState(false);
  return (
    <div className="grid gap-4">
      <div className="grid gap-1">
        <div className="flex items-center gap-1 px-2">
          <SectionLabel>Saved views</SectionLabel>
          <IconButton
            label="Add view"
            icon={Plus}
            className="ml-auto"
            onClick={() => setAdding(true)}
          />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <IconButton label="Logs menu" icon={MoreHorizontal} />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {gcp && (
                <DropdownMenuItem onSelect={() => setEditingEnvs(true)}>
                  <Settings2 aria-hidden /> Edit environments
                </DropdownMenuItem>
              )}
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => void exportViews()}>
                <Download aria-hidden /> Export views as YAML
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => void importViews()}>
                <Upload aria-hidden /> Import views from YAML
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
        <CloudViewsPanel
          views={views}
          onOpen={(query) => props.onView({ mode: 'explorer', query })}
          onRemove={(name) => void removeView(name)}
        />
      </div>
      {gcp && (
        <>
          <div className="grid gap-1">
            <SectionLabel className="px-2">Suggested queries</SectionLabel>
            {queries?.suggested.map(({ name, query }) => (
              <button key={name} type="button" className={ROW} onClick={() => run(query)}>
                {name}
              </button>
            ))}
          </div>
          <div className="grid min-w-0 gap-1">
            <SectionLabel className="px-2">Recent queries</SectionLabel>
            <Muted size="xs" className="px-2">
              {queries?.recent.length
                ? 'Run with the current services and time range.'
                : 'Searches in this window appear here.'}
            </Muted>
            {queries?.recent.map((query) => {
              const label = searchQuery(query);
              return (
                <button type="button" className={ROW} key={label} onClick={() => run(query)}>
                  <span className="truncate" title={label}>
                    {label}
                  </span>
                </button>
              );
            })}
          </div>
        </>
      )}
      <div className="grid gap-1">
        <SectionLabel className="px-2">Asks</SectionLabel>
        {asks.data?.asks.length ? (
          <ul aria-label="Asks">
            {asks.data.asks.slice(0, 8).map((ask) => (
              <li key={ask.id}>
                <button
                  type="button"
                  aria-current={props.view.ask === ask.id ? 'page' : undefined}
                  className={cn(ROW, 'aria-[current=page]:bg-picked')}
                  onClick={() =>
                    props.onView({
                      mode: 'explorer',
                      query: ask.turns.at(-1)?.query ?? {},
                      ask: ask.id,
                    })
                  }
                >
                  <MessageSquareText
                    aria-hidden
                    className="size-3.5 shrink-0 text-muted-foreground"
                  />
                  <span className="truncate">{ask.turns[0]?.question}</span>
                  {ask.turns.length > 1 && (
                    <span className="ml-auto text-[10.5px] text-muted-foreground tabular-nums">
                      {ask.turns.length}
                    </span>
                  )}
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <Muted size="xs" className="px-2">
            No Asks yet.
          </Muted>
        )}
      </div>
      {editingEnvs && gcp && (
        <CloudEnvsDialog
          gcp={gcp}
          onCancel={() => setEditingEnvs(false)}
          onSaved={() => {
            setEditingEnvs(false);
            void refresh();
          }}
        />
      )}
      {adding && <SaveViewDialog filters={props.view.query} onDone={() => setAdding(false)} />}
    </div>
  );
}
