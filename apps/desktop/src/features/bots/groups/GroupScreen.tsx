import type { GroupDetail } from '@mesa/core';
import { Users } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { KeptColumn } from '@/components/layout/KeptColumn';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { useKept, writeKept } from '@/lib/keptValue';
import { useElementWidth } from '@/lib/window/useElementSize';
import { OpenItemContext } from '../activity/openItem';
import { type Bots, useBotsContext } from '../useBots';
import { GroupChat } from './chat/GroupChat';
import { GroupComposer } from './chat/GroupComposer';
import { useGroupDraft } from './chat/useGroupDraft';
import { GroupHeader } from './GroupHeader';
import { groupOf, seenKey } from './groupIds';
import { GroupPanel, type PanelView } from './panel/GroupPanel';
import { useGroup } from './useGroup';

/** From this many pixels the panel fits beside the chat. */
const BESIDE = 820;
const PANEL = { min: 280, max: 560, initial: 340, step: 20 };
const CHAT_MIN = 420;

/** The chat `id` of a group, with who is in it and what they work on beside it. */
export function GroupScreen({ id, settings }: { id: string; settings?: true }) {
  const bots = useBotsContext();
  const group = useGroup(id);
  const { data } = group;
  const newest = data?.messages.at(-1)?.at;
  useEffect(() => {
    if (newest) writeKept(seenKey(groupOf(id)), newest);
  }, [id, newest]);
  if (!bots || (!data && !group.error)) return <WorkingState>Loading the group</WorkingState>;
  if (!data)
    return group.error?.code === 'not_found' ? (
      <CenteredState icon={Users} title="No such group" message="It was removed." />
    ) : (
      <RetryState message={group.error?.message ?? ''} onRetry={() => void group.refresh()} />
    );
  return (
    <Shown
      group={data}
      bots={bots}
      settings={settings}
      onOlder={group.older}
      onChanged={group.refreshEverywhere}
    />
  );
}

function Shown(props: {
  group: GroupDetail;
  bots: Bots;
  settings?: true;
  onOlder: () => void;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots } = props;
  const row = useRef<HTMLElement>(null);
  const beside = useElementWidth(row, 1200) >= BESIDE;
  const [kept, keep] = useKept('mesa.bots.group.panel');
  const [view, setView] = useState<PanelView>(props.settings ? 'settings' : 'team');
  /** Laid over the chat it shows only once asked for. */
  const [over, setOver] = useState(props.settings === true);
  const draft = useGroupDraft(group.chat);
  const open = beside ? kept !== 'hidden' || over : over;
  const show = (next: PanelView | undefined) => {
    setOver(next !== undefined);
    if (beside) keep(next ? undefined : 'hidden');
    setView(next ?? 'team');
  };
  const changed = () => Promise.all([props.onChanged(), bots.refresh()]);
  return (
    <OpenItemContext value={(item, among) => show({ item, among })}>
      <section
        ref={row}
        aria-label={group.name}
        className="relative flex h-full min-w-0 overflow-hidden"
      >
        <div className="flex min-w-0 flex-1 flex-col">
          <GroupHeader
            group={group}
            bots={bots}
            panel={open}
            onPanel={() => show(open ? undefined : 'team')}
            onSettings={() => show('settings')}
            onChanged={changed}
          />
          <GroupChat
            group={group}
            bots={bots}
            onReply={draft.mention}
            onOlder={props.onOlder}
            onChanged={changed}
          />
          <GroupComposer group={group} bots={bots} draft={draft} onChanged={changed} />
        </div>
        {open && (
          <KeptColumn
            side="right"
            name="mesa.bots.group.panel.width"
            label="Resize the group's panel"
            bounds={PANEL}
            keep={CHAT_MIN}
            over={!beside}
          >
            <GroupPanel
              group={group}
              bots={bots}
              view={view}
              onView={setView}
              onHide={() => show(undefined)}
              onChanged={changed}
            />
          </KeptColumn>
        )}
      </section>
    </OpenItemContext>
  );
}
