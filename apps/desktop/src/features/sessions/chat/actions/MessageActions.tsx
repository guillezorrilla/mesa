import type { ChatMessage } from '@mesa/core';
import {
  Bell,
  Clipboard,
  Copy,
  FileCode,
  GitFork,
  MessageCircleQuestion,
  MessagesSquare,
  Pencil,
  Pin,
  PinOff,
  Quote,
  RefreshCw,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { type ReactNode, use, useLayoutEffect, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { useToast } from '@/components/status/Toast';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { cn } from '@/lib/utils';
import { MessageTime } from '../messages/MessageTime';
import { useRowChoice } from '../reading/reading';
import { VoiceContext } from '../voice/useChatVoice';
import { ReplyFooter } from './ReplyFooter';
import { MessageContext } from './useMessageActions';

export function MessageActions({
  message,
  children,
}: {
  message: ChatMessage;
  children: ReactNode;
}) {
  const a = use(MessageContext);
  const reader = use(VoiceContext)?.reader;
  const reading = reader?.reading === message.id;
  const { clipboard } = usePlatform();
  const toast = useToast();
  const [raw, setRaw] = useRowChoice(`raw:${message.id}`, false);
  const top = useRef<number>(undefined);
  const row = useRef<HTMLLIElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const you = message.from === 'you';
  const { id, text } = message;
  const selected = a?.selected?.id === id ? a.selected : undefined;
  const passage = selected ?? { id, text };
  const pinned = a?.pins.some((p) => p.id === id);
  const point = a?.forks?.after.get(id);
  const toggle = () => {
    top.current = row.current?.getBoundingClientRect().top;
    setRaw(!raw);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: anchor the same row after the replacement.
  useLayoutEffect(() => {
    const view = row.current?.closest<HTMLElement>('[data-testid=chat-messages]');
    if (view && row.current && top.current !== undefined)
      view.scrollTop += row.current.getBoundingClientRect().top - top.current;
    top.current = undefined;
  }, [raw]);
  const copy = async (rich: boolean) => {
    try {
      if (rich && content.current) {
        const body = content.current.cloneNode(true) as HTMLElement;
        for (const el of body.querySelectorAll('button,script,style,svg,img')) el.remove();
        await navigator.clipboard.write([
          new ClipboardItem({
            'text/html': new Blob([body.innerHTML], { type: 'text/html' }),
            'text/plain': new Blob([body.textContent ?? text], { type: 'text/plain' }),
          }),
        ]);
      } else await clipboard.write(text);
      toast('Message copied', 'confirmation');
    } catch {
      toast('Could not copy this message', 'alert');
    }
  };
  const actions = [
    { label: 'Copy Markdown', icon: Copy, run: () => void copy(false) },
    {
      label: 'Copy rich text',
      icon: Clipboard,
      run: () => void copy(true),
      hidden: raw || typeof ClipboardItem === 'undefined',
    },
    { label: raw ? 'Show formatted message' : 'Raw Markdown', icon: FileCode, run: toggle },
    {
      label: reading ? 'Stop reading' : 'Read aloud',
      icon: reading ? VolumeX : Volume2,
      run: () => (reading ? reader?.stop() : reader?.read(message)),
      hidden: !reader || message.from !== 'agent' || message.streaming,
    },
    {
      label: selected ? 'Quote selection' : 'Quote message',
      icon: Quote,
      run: () => a?.compose.current?.(passage),
      hidden: !a?.live,
    },
    {
      label: 'Ask about selection',
      icon: MessageCircleQuestion,
      run: () => a?.compose.current?.(passage, 'ask'),
      hidden: !selected || !a?.live,
    },
    {
      label: pinned ? 'Unpin message' : 'Pin message',
      icon: pinned ? PinOff : Pin,
      run: () => a?.pin(passage),
      hidden: !a,
    },
    {
      label: 'Ask in side chat',
      icon: MessagesSquare,
      run: () => a?.tools?.open?.('Side chat', passage),
      hidden: !a?.tools?.open || !a.tools.supported,
    },
    {
      label: 'Regenerate reply',
      icon: RefreshCw,
      run: () => a?.regenerate(id),
      hidden: you || !a?.canRegenerate(id),
    },
    {
      label: a?.unread === id ? 'Mark read' : 'Mark unread from here',
      icon: Bell,
      run: () => a?.markUnread(a.unread === id ? undefined : id),
      hidden: !a || id.startsWith('shared-'),
    },
    { label: 'Fork from here', icon: GitFork, run: () => point && a?.fork(point), hidden: !point },
    {
      label: 'Edit and resend',
      icon: Pencil,
      run: () => a?.setEdit(message),
      hidden: !you || !a?.forks?.before.has(id),
    },
  ].filter((action) => !action.hidden);
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <li
          ref={row}
          tabIndex={-1}
          data-chat-message={id}
          className={cn(
            'group/row relative flex min-w-0 flex-col rounded-md focus-visible:ring-2 focus-visible:ring-ring',
            you && 'items-end',
          )}
        >
          <MessageTime at={message.at} side={you ? 'right' : 'left'} />
          <div ref={content} className={cn('flex w-full min-w-0', you && 'justify-end')}>
            {raw ? (
              <pre className="whitespace-pre-wrap break-words font-mono text-sm">{text}</pre>
            ) : (
              children
            )}
          </div>
          <div
            className={cn(
              'flex max-w-full flex-wrap items-center gap-x-3',
              selected && 'sticky bottom-1 z-10 self-start rounded-lg bg-popover px-2 shadow-sm',
            )}
          >
            {!you && <ReplyFooter message={message} />}
            <fieldset
              data-message-actions
              aria-label="Message actions"
              className={cn(
                'flex items-center rounded-lg text-muted-foreground opacity-0 transition-opacity group-hover/row:opacity-100 group-focus-within/row:opacity-100',
                (selected || pinned || reading) && 'opacity-100',
              )}
            >
              {actions.map(({ icon, label, run }) => (
                <IconButton
                  key={label}
                  icon={icon}
                  label={label}
                  className="size-7"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={run}
                />
              ))}
            </fieldset>
          </div>
        </li>
      </ContextMenuTrigger>
      <ContextMenuContent onCloseAutoFocus={(event) => event.preventDefault()}>
        {actions.map(({ label, icon: Icon, run }) => (
          <ContextMenuItem key={label} onSelect={run}>
            <Icon aria-hidden />
            {label}
          </ContextMenuItem>
        ))}
      </ContextMenuContent>
    </ContextMenu>
  );
}
