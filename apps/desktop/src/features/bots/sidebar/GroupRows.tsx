import { shortAgo } from '@mesa/core/browser';
import { Users } from 'lucide-react';
import { Spinner } from '@/components/status/Spinner';
import { useOptional } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { botLabel } from '../botName';

/** The groups of bots, under the bots: each opens as a chat. */
export function GroupRows(props: { view: WorkspaceView; onView: (view: WorkspaceView) => void }) {
  const { view, onView } = props;
  const now = useNow();
  const { data, refresh } = useOptional('bots.groups');
  useSessionEvents(() => void refresh());
  if (!data?.groups.length) return null;
  return (
    <ul aria-label="Groups" className="mt-1 space-y-0.5">
      {data.groups.map((group) => {
        const open = view.kind === 'bot-group' && view.id === group.id;
        return (
          <li key={group.id}>
            <button
              type="button"
              data-testid="sidebar-group"
              aria-current={open ? 'page' : undefined}
              className={cn(
                'flex w-full min-w-0 items-center gap-2.5 rounded-md px-2 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
                open && 'bg-ring/15 hover:bg-ring/20',
              )}
              onClick={() => onView({ kind: 'bot-group', id: group.id })}
            >
              <span className="flex size-8 shrink-0 items-center justify-center rounded bg-muted text-muted-foreground">
                <Users aria-hidden className="size-4" />
              </span>
              <span className="min-w-0 flex-1">
                <span className={cn('block truncate text-[13px]', open && 'font-medium')}>
                  {group.name}
                </span>
                <span className="block truncate text-[11px] text-muted-foreground">
                  {group.members.map(botLabel).join(', ')}
                </span>
              </span>
              <span className="shrink-0 self-start text-[11px] text-muted-foreground tabular-nums">
                {group.open.length > 0 ? (
                  <Spinner className="size-3 text-state-working" />
                ) : (
                  group.lastAt && shortAgo(group.lastAt, now)
                )}
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
