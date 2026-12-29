import type { ImportListRow } from '@mesa/core';
import {
  BookOpen,
  ChevronRight,
  ExternalLink,
  Globe,
  Library,
  RefreshCw,
  TriangleAlert,
} from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { AgoTime } from '@/components/figures/AgoTime';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import { useCommand } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';

/** Read only the expanded note. Its first paragraph follows the import-notes title. */
function NoteSummary({ path }: { path: string }) {
  const { data, error, refresh } = useCommand('vault.read', { path });
  if (error)
    return (
      <RetryAlert title="Could not read this note" message={error.message} onRetry={refresh} />
    );
  if (!data) return <Working>Reading note</Working>;
  const summary =
    data.preview === 'markdown'
      ? data.body
          .replace(/^# [^\n]+\n/, '')
          .trim()
          .split(/\n\s*\n/)[0]
      : undefined;
  return summary ? (
    <p className="max-w-[66ch] line-clamp-5 text-sm leading-relaxed wrap-anywhere">{summary}</p>
  ) : null;
}

export function ImportedItems(props: {
  items: ImportListRow[];
  acting: boolean;
  onRefresh: (id: string) => void;
  onOpen: (item: ImportListRow) => void;
}) {
  const [shown, setShown] = useState<string>();
  const [filter, setFilter] = useState('');
  const query = filter.trim().toLowerCase();
  const search = props.items.length > 5 || !!filter;
  const rows = props.items.filter((item) =>
    [item.title, item.id, item.source].join(' ').toLowerCase().includes(query),
  );
  if (!props.items.length)
    return (
      <CenteredState
        icon={Library}
        title="Nothing imported yet."
        message="Paste a link or issue key, or browse a connected source."
      />
    );
  return (
    <>
      {search && (
        <FilterField
          label="Filter project notes"
          placeholder="Filter by title or source"
          value={filter}
          onChange={setFilter}
        />
      )}
      {!rows.length && <Muted>No matching notes.</Muted>}
      <ul className="divide-y border-y">
        {rows.map((item) => {
          const expanded = shown === item.url;
          const { icon: Mark, tint } =
            item.source === 'web'
              ? { icon: Globe, tint: 'text-muted-foreground' }
              : SOURCE_MARKS[item.source];
          const refresh = () => props.onRefresh(item.selector ?? item.id);
          return (
            <li
              key={item.snapshot}
              data-testid="import-item"
              className={cn('min-w-0', expanded && 'bg-panel')}
            >
              <MenuRow
                aria-expanded={expanded}
                onClick={() => setShown(expanded ? undefined : item.url)}
                className="h-auto py-2 whitespace-normal text-left"
              >
                <Mark aria-hidden className={cn('size-4 shrink-0', tint)} />
                <span className="min-w-0 flex-1">
                  <span className="block font-medium wrap-anywhere" title={item.url}>
                    {item.title}
                  </span>
                  <span className="mt-0.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
                    <span className="truncate">
                      {item.source} / {item.id}
                    </span>
                    {!item.note && (
                      <span className="flex items-center gap-1 text-state-waiting">
                        <TriangleAlert aria-hidden className="size-3.5" />
                        Note missing
                      </span>
                    )}
                    <AgoTime at={item.fetched} />
                  </span>
                </span>
                <ChevronRight
                  aria-hidden
                  className={cn('size-4 text-muted-foreground', expanded && 'rotate-90')}
                />
              </MenuRow>
              {expanded && (
                <div className="space-y-3 pr-4 pb-4 pl-9">
                  {item.note ? (
                    <NoteSummary path={item.note} />
                  ) : (
                    <Muted>The source is saved. Write a note to link it to this project.</Muted>
                  )}
                  <div className="flex flex-wrap items-center gap-1">
                    {!item.note && (
                      <Button size="sm" disabled={props.acting} onClick={refresh}>
                        <BookOpen aria-hidden />
                        Retry note
                      </Button>
                    )}
                    <Button
                      size="sm"
                      variant={item.note ? 'secondary' : 'ghost'}
                      aria-label={`Open ${item.id} in Obsidian`}
                      onClick={() => props.onOpen(item)}
                    >
                      <ExternalLink aria-hidden />
                      {item.note ? 'Open in Obsidian' : 'Open snapshot'}
                    </Button>
                    {item.note && (
                      <IconButton
                        label={`Refresh ${item.id}`}
                        icon={RefreshCw}
                        disabled={props.acting}
                        onClick={refresh}
                      />
                    )}
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}
