import type { GroupDetail } from '@mesa/core';
import { ArrowLeft, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { PanelBody } from '@/features/sessions/pane/PanelBody';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { BotItemView } from '../../panel/item/BotItemView';
import { itemSteps } from '../../panel/item/itemSteps';
import type { Bots } from '../../useBots';
import { groupActivity } from '../groupActivity';
import { GroupItems } from './GroupItems';
import { GroupSettings } from './GroupSettings';
import { MemberRow } from './MemberRow';

/** What the panel shows: who is in the group and their work, one item, or the group's settings. */
export type PanelView = 'team' | 'settings' | { item: string; among?: readonly string[] };

export function GroupPanel(props: {
  group: GroupDetail;
  bots: Bots;
  view: PanelView;
  onView: (view: PanelView) => void;
  onHide: () => void;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots, view, onView } = props;
  const now = useNow();
  const { members } = groupActivity(group, bots, now);
  const item = typeof view === 'object' && group.items.find(({ id }) => id === view.item);
  const among = (typeof view === 'object' && view.among) || [];
  const owner = item ? bots.named(item.bot) : undefined;
  if (item && owner)
    return (
      <PanelBody label={`${group.name}'s panel`} className="@container">
        <BotItemView
          back="the group"
          key={owner.id}
          bots={bots}
          bot={owner}
          id={item.id}
          steps={itemSteps(
            among,
            (id) => id === item.id,
            (id) => onView({ item: id, among }),
          )}
          onBack={() => onView('team')}
        />
      </PanelBody>
    );
  return (
    <PanelBody label={`${group.name}'s panel`} className="@container">
      <div className="flex h-14 shrink-0 items-center justify-between gap-2 border-b pr-2 pl-4">
        {view === 'settings' ? (
          <Button
            variant="ghost"
            size="sm"
            className="-ml-2 text-muted-foreground"
            onClick={() => onView('team')}
          >
            <ArrowLeft aria-hidden /> Settings
          </Button>
        ) : (
          <h3 className="font-medium text-sm">{group.team ? 'Team' : 'Group'}</h3>
        )}
        <IconButton label="Close the panel" icon={X} onClick={props.onHide} />
      </div>
      <div className={cn('min-h-0 flex-1 overflow-y-auto px-4 py-4', ABOVE_TOAST)}>
        {view === 'settings' ? (
          <GroupSettings group={group} bots={bots} onChanged={props.onChanged} />
        ) : (
          <div className="space-y-6">
            <FoldGroup name="Members" count={members.length}>
              <ul className="space-y-1">
                {members.map((member) => (
                  <MemberRow key={member.bot.id} {...member} group={group} bots={bots} />
                ))}
              </ul>
            </FoldGroup>
            {group.items.length ? (
              <GroupItems items={group.items} bots={bots} />
            ) : (
              <Muted size="xs">
                No work items yet. A bot adds one when it starts on something, and you see here who
                has it.
              </Muted>
            )}
          </div>
        )}
      </div>
    </PanelBody>
  );
}
