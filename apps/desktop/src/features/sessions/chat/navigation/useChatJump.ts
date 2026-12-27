import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { HomeRow } from '@/features/bots/activity/homeRows';
import { rowId } from './history';

export function useChatJump(
  list: RefObject<HTMLDivElement | null>,
  rows: HomeRow[],
  jump: (id: string, offset?: number) => void,
  request: () => void,
) {
  const reached = useRef<(() => void) | undefined>(undefined);
  const [target, setTarget] = useState<string>();
  useEffect(() => {
    const section = list.current?.closest<HTMLElement>('[data-chat-panel]');
    if (!section) return;
    const go = (event: Event) => {
      const detail = (event as CustomEvent).detail;
      reached.current = detail?.reached;
      const id = detail?.id ?? detail;
      if (typeof id === 'string') setTarget(id);
    };
    section.addEventListener('mesa-chat-jump', go);
    return () => section.removeEventListener('mesa-chat-jump', go);
  }, [list]);
  const found =
    target &&
    rows.find(
      (row) =>
        rowId(row) === target ||
        (row.kind === 'worked' && row.items.some((item) => item.id === target)),
    );
  useLayoutEffect(() => {
    if (!target) return;
    if (!found) return request();
    const id = rowId(found);
    // Wait for the virtual window and any enclosing work to reveal the message.
    const mounted = Array.from(
      list.current?.querySelectorAll<HTMLElement>('[data-chat-row]') ?? [],
    ).find((node) => node.dataset.chatRow === id);
    if (!mounted) return jump(id);
    const message = Array.from(mounted.querySelectorAll<HTMLElement>('[data-chat-message]')).find(
      (node) => node.dataset.chatMessage === target,
    );
    const offset =
      message && message.getBoundingClientRect().top - mounted.getBoundingClientRect().top;
    jump(id, (offset ?? 0) - 48);
    message?.focus({ preventScroll: true });
    reached.current?.();
    reached.current = undefined;
    setTarget(undefined);
  }, [target, found, jump, request, list]);
  return found || undefined;
}
