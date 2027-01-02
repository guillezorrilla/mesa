import type { BotGroup } from '@mesa/core';
import { EVERYONE, namedIn } from '@mesa/core/browser';
import { ArrowUp, ChevronDown, Paperclip, Square, Users } from 'lucide-react';
import { useState } from 'react';
import { flushSync } from 'react-dom';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Textarea } from '@/components/ui/textarea';
import { ComposerMenu } from '@/features/sessions/chat/composer/ComposerMenu';
import { submitsPrompt } from '@/features/sessions/chat/composer/delivery';
import { useMenuKeys } from '@/features/sessions/chat/composer/useMenuKeys';
import { complete, mentionQuery } from '@/features/sessions/mention/mentions';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useChange } from '@/lib/calls/useChange';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import { audience } from '../audience';
import type { GroupDraft } from './useGroupDraft';

/**
 * Says something in the group: to the bots named with `@`, else to whom answers by default. Refused,
 * it stays typed. While a turn runs, an empty field's Send is Stop.
 */
export function GroupComposer(props: {
  group: BotGroup;
  bots: Bots;
  draft: GroupDraft;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots, draft } = props;
  const { text, setText, field } = draft;
  const { change, acting } = useChange(props.onChanged);
  const { pickFile } = usePlatform();
  const [caret, setCaret] = useState(0);
  const few = group.members.length < 2;
  const off = bots.off ?? (few ? 'It has fewer than 2 bots left. Add one in its settings.' : '');
  const query = mentionQuery(text, caret)?.toLowerCase();
  const offered = [EVERYONE, ...group.members].filter((name) => name.includes(query ?? ''));
  const menu = useMenuKeys({
    items: offered,
    query,
    text,
    pick: (name) => {
      const next = complete(text, caret, name);
      // As in the chat's menu: the field has its text and its caret before the next key.
      flushSync(() => {
        setText(next.text);
        setCaret(next.caret);
      });
      field.current?.setSelectionRange(next.caret, next.caret);
      return next.text;
    },
  });
  const send = async () => {
    if (!text.trim() || off || acting) return;
    const to = namedIn(text, group);
    const sent = await change('bots.groupPost', { id: group.chat, text, to });
    // What was typed meanwhile is the next message.
    if (sent && field.current?.value === text) setText('');
  };
  const attach = async () => {
    const path = await pickFile();
    if (!path) return;
    setText(`${text}${text && !/\s$/.test(text) ? ' ' : ''}${path} `);
    field.current?.focus();
  };
  const stops = group.open.length > 0 && !text.trim();
  return (
    <div className="mx-auto w-full max-w-3xl shrink-0 px-5 pb-4">
      <form
        className="relative min-w-0 rounded-2xl border border-input bg-card p-2.5 shadow-sm transition-[border-color,box-shadow] focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/15"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <ComposerMenu
          label="Bots of the group"
          groups={menu.open ? [{ label: 'Who should answer', items: offered }] : []}
          active={menu.active}
          keyOf={(name) => name}
          onPick={menu.pick}
        >
          {(name) => <Mentioned name={name} bots={bots} />}
        </ComposerMenu>
        <Textarea
          ref={field}
          aria-label="Message"
          placeholder={off || `Message ${group.name}...   @ to ask one bot or everyone`}
          rows={1}
          autoFocus
          className="max-h-[min(15rem,30vh)] min-h-12 min-w-0 resize-none border-0 bg-transparent px-1.5 py-1 text-foreground leading-6 shadow-none focus-visible:ring-0 md:text-[15px] dark:bg-transparent"
          value={text}
          maxLength={8000}
          disabled={Boolean(off)}
          onChange={({ target }) => {
            setText(target.value);
            setCaret(target.selectionStart);
          }}
          onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
          onKeyDown={(event) => {
            if (menu.onKeyDown(event) || !submitsPrompt(event, 'enter')) return;
            event.preventDefault();
            void send();
          }}
        />
        <div className="mt-1 flex items-center gap-1 text-muted-foreground">
          <IconButton
            label="Add a file"
            icon={Paperclip}
            disabled={Boolean(off)}
            onClick={() => void attach()}
          />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                data-testid="group-audience"
                className="min-w-0 shrink text-muted-foreground"
              >
                <span className="truncate">{audience(text, group)}</span>
                <ChevronDown aria-hidden />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start">
              <DropdownMenuLabel>Who answers when you name nobody</DropdownMenuLabel>
              {(['lead', 'everyone'] as const).map((value) => (
                <DropdownMenuCheckboxItem
                  key={value}
                  checked={group.replies === value}
                  onCheckedChange={() =>
                    void change('bots.groupSet', { id: group.id, key: 'replies', value })
                  }
                >
                  {value === 'everyone'
                    ? 'Everyone, then the lead sums up'
                    : `The lead${group.lead ? `, ${botLabel(group.lead)}` : ''}`}
                </DropdownMenuCheckboxItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
          {stops ? (
            <Button
              type="button"
              size="icon-sm"
              data-testid="stop-group"
              className="ml-auto rounded-full bg-ring text-background hover:bg-ring/90"
              disabled={acting}
              aria-label="Stop all"
              title="Stop all"
              onClick={() => void change('bots.groupStop', { id: group.chat })}
            >
              <Square aria-hidden className="size-3 fill-current" />
            </Button>
          ) : (
            <Button
              type="submit"
              size="icon-sm"
              className="ml-auto rounded-full bg-ring text-background hover:bg-ring/90"
              disabled={acting || !text.trim() || Boolean(off)}
              aria-label="Send"
            >
              <ArrowUp aria-hidden />
            </Button>
          )}
        </div>
      </form>
    </div>
  );
}

function Mentioned({ name, bots }: { name: string; bots: Bots }) {
  const bot = bots.named(name);
  return (
    <>
      {bot ? <BotAvatar avatar={bot.avatar} size={16} /> : <Users aria-hidden />}
      <span className="truncate">{bot ? botLabel(name) : 'Everyone'}</span>
    </>
  );
}
