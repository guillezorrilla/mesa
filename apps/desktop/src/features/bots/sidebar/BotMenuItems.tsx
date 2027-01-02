import type { Bot } from '@mesa/core';
import {
  Bell,
  BellOff,
  CirclePause,
  CirclePlay,
  CopyPlus,
  FileOutput,
  GitPullRequestArrow,
  Link,
  Mail,
  MailOpen,
  MessageCirclePlus,
  MessageSquare,
  Pencil,
  Pin,
  PinOff,
  RotateCcw,
  Settings,
  Trash2,
} from 'lucide-react';
import type { ComponentType, ReactNode } from 'react';
import { useToast } from '@/components/status/Toast';
import { useUnreadContext } from '@/features/sessions/useUnread';
import { useChange } from '@/lib/calls/useChange';
import { useOptional } from '@/lib/calls/useCommand';
import type { BotActivity } from '../botActivity';
import { botLabel } from '../botName';
import { usePauses } from '../pause/usePauses';
import type { Bots } from '../useBots';
import { useCopyBotLink } from '../useCopyBotLink';

export type BotMenuProps = {
  bot: Bot;
  bots: Bots;
  activity: BotActivity;
  /** Reads again what shows the bot, once it is changed here. */
  onChanged?: () => Promise<unknown>;
};

/** What can be done with a bot, in every menu of it, drawn with the menu's own `Item` and `Separator`. */
export function BotMenuItems({
  bot,
  bots,
  activity,
  onChanged,
  Item,
  Separator,
}: BotMenuProps & {
  Item: ComponentType<{
    variant?: 'default' | 'destructive';
    disabled?: boolean;
    onSelect: () => void;
    children: ReactNode;
  }>;
  Separator: ComponentType;
}) {
  const { name } = bot;
  const { resume } = usePauses(bots);
  const { change } = useChange(() => Promise.all([bots.refresh(), onChanged?.()]));
  const toast = useToast();
  const copyLink = useCopyBotLink();
  const library = useOptional('library.status').data;
  const marks = useUnreadContext();
  const { home, chats, workers, threads } = activity;
  const unread = [home, ...chats, ...workers, ...threads].filter(
    (row) => row && marks?.unread(row),
  );
  const mark = unread.length ? unread : [home];
  const ids = mark.flatMap((row) => (row ? [row.id] : []));
  const pinned = bots.places.order.pinned.map((each) => each.name);
  const isPinned = pinned.includes(name);
  return (
    <>
      <Item onSelect={() => void bots.openChat(name)}>
        <MessageSquare aria-hidden /> Open chat
      </Item>
      <Item onSelect={() => bots.openDialog({ kind: 'chat', name })}>
        <MessageCirclePlus aria-hidden /> New chat
      </Item>
      <Item
        onSelect={() =>
          bots.places.pin(isPinned ? pinned.filter((each) => each !== name) : [...pinned, name])
        }
      >
        {isPinned ? <PinOff aria-hidden /> : <Pin aria-hidden />}
        {isPinned ? 'Unpin' : 'Pin to top'}
      </Item>
      <Separator />
      {bot.paused ? (
        <Item onSelect={() => void resume(name).then(() => onChanged?.())}>
          <CirclePlay aria-hidden /> Resume
        </Item>
      ) : (
        <Item onSelect={() => bots.openDialog({ kind: 'pause', name })}>
          <CirclePause aria-hidden /> Pause
        </Item>
      )}
      <Item
        onSelect={async () => {
          const set = await change('bots.set', { name, change: [['muted', String(!bot.muted)]] });
          if (set?.muted)
            toast(`${botLabel(name)} is muted. Its questions wait in Needs you.`, 'confirmation');
        }}
      >
        {bot.muted ? <Bell aria-hidden /> : <BellOff aria-hidden />}
        {bot.muted ? 'Unmute notifications' : 'Mute notifications'}
      </Item>
      {/* A bot that was never started has nothing to mark. */}
      <Item disabled={!marks || !ids.length} onSelect={() => marks?.mark(ids, !unread.length)}>
        {unread.length ? <MailOpen aria-hidden /> : <Mail aria-hidden />}
        {unread.length ? 'Mark read' : 'Mark unread'}
      </Item>
      <Separator />
      <Item onSelect={() => bots.openDialog({ kind: 'rename', name })}>
        <Pencil aria-hidden /> Rename
      </Item>
      <Item onSelect={() => bots.openSettings(name)}>
        <Settings aria-hidden /> Settings
      </Item>
      <Item onSelect={() => bots.openDialog({ kind: 'fresh', name })}>
        <RotateCcw aria-hidden /> Fresh start
      </Item>
      <Separator />
      <Item onSelect={() => bots.openDialog({ kind: 'like', name })}>
        <CopyPlus aria-hidden /> New bot like this one
      </Item>
      <Item onSelect={() => bots.openDialog({ kind: 'export', name })}>
        <FileOutput aria-hidden /> Export
      </Item>
      <Item onSelect={() => void copyLink({ kind: 'bot', id: bot.id })}>
        <Link aria-hidden /> Copy link
      </Item>
      {library?.joined && (
        <Item onSelect={() => bots.openDialog({ kind: 'propose', name })}>
          <GitPullRequestArrow aria-hidden /> Propose to {library.name}
        </Item>
      )}
      <Separator />
      <Item variant="destructive" onSelect={() => bots.openDialog({ kind: 'remove', name })}>
        <Trash2 aria-hidden /> Remove
      </Item>
    </>
  );
}
