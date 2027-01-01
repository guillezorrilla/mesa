import { COMMAND_ICONS } from '@/features/search/hitIcon';
import { cn } from '@/lib/utils';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/** Above the bots: how many things wait on the person from all of them, which opens their list. */
export function NeedsYouRow(props: {
  count: number;
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
}) {
  const open = props.view.kind === 'needs-you';
  if (!props.count && !open) return null;
  const Icon = COMMAND_ICONS['needs-you'];
  return (
    <button
      type="button"
      data-testid="sidebar-needs-you"
      aria-current={open ? 'page' : undefined}
      className={cn(
        'mb-0.5 flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-left text-[13px] hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
        open && 'bg-ring/15 font-medium hover:bg-ring/20',
      )}
      onClick={() => props.onView({ kind: 'needs-you' })}
    >
      <span className="flex w-8 shrink-0 justify-center">
        <Icon aria-hidden className={cn('size-4', props.count > 0 && 'text-state-waiting')} />
      </span>
      <span className="flex-1">Needs you</span>
      {props.count > 0 && (
        <span className="text-state-waiting text-xs tabular-nums">{props.count}</span>
      )}
    </button>
  );
}
