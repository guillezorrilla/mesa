import type { Bot } from '@mesa/core';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { Bots } from '../useBots';
import { GroupRow } from './GroupRow';

/** The groups of bots, each a chat, and each team with its bots under it. */
export function GroupRows(props: {
  bots: Bots;
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  /** The shown session and the bot it is of. */
  shown?: string;
  open?: Bot;
  onArchive?: (id: string) => void;
}) {
  const { groups } = props.bots;
  if (!groups.length) return null;
  return (
    <ul aria-label="Groups" className="space-y-0.5">
      {groups.map((group) => (
        <GroupRow key={group.id} {...props} group={group} />
      ))}
    </ul>
  );
}
