import { timeAgo } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import type { ReactNode, Ref } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { Kbd } from '@/components/text/Kbd';
import { useNow } from '@/lib/time/useNow';
import type { Prs } from '../usePrs';
import type { QueueTab, queueGroups } from './queueGroups';

/** The Reviews list's head: its tabs with their counts, the filter, the project picker and Refresh. */
export function QueueBar(props: {
  prs: Prs;
  /** A newer list is there, held back while the pointer is over the rows. */
  waits: boolean;
  tabs: ReturnType<typeof queueGroups>['tabs'];
  tab: QueueTab;
  onTab: (tab: QueueTab) => void;
  query: string;
  onQuery: (query: string) => void;
  filter: Ref<HTMLInputElement>;
  picker: ReactNode;
}) {
  const { list, readAt, readAgain, busy } = props.prs;
  const now = useNow();
  return (
    <div className="@container">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <h2 className="font-semibold text-xl tracking-tight">Reviews</h2>
        <TabLine
          label="Whose turn"
          look="pill"
          className="flex-wrap"
          value={props.tab}
          onChange={props.onTab}
          tabs={props.tabs.map(
            ({ key, label, count }) =>
              [
                key,
                <span key={key}>
                  {label}
                  {list.data && count !== undefined && (
                    <span className="ml-2 text-muted-foreground tabular-nums">{count}</span>
                  )}
                </span>,
              ] as const,
          )}
        />
        <div className="ml-auto flex min-w-64 flex-1 items-center justify-end gap-2">
          <span role="status" className="truncate text-muted-foreground text-xs">
            {props.waits
              ? 'Updates when the pointer is off the list'
              : busy && list.data && 'Refreshing...'}
          </span>
          <FilterField
            ref={props.filter}
            label="Filter pull requests"
            placeholder="Title, person or number"
            value={props.query}
            onChange={props.onQuery}
            hint={<Kbd className="@max-4xl:hidden">/</Kbd>}
            className="h-8 max-w-64"
          />
          <div className="w-36 shrink-0 @max-4xl:w-32">{props.picker}</div>
          <IconButton
            label="Refresh"
            icon={RefreshCw}
            title={
              readAt
                ? `Refresh, checked ${timeAgo(new Date(readAt).toISOString(), now)}`
                : 'Refresh'
            }
            disabled={busy}
            className={busy ? '[&_svg]:animate-spin motion-reduce:[&_svg]:animate-none' : ''}
            onClick={readAgain}
          />
        </div>
      </div>
    </div>
  );
}
