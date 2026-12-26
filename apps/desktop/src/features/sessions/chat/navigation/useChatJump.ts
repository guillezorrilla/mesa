import { type RefObject, useEffect, useState } from 'react';
import type { HomeRow } from '@/features/bots/activity/homeRows';
import { rowId } from './history';

export function useChatJump(
  list: RefObject<HTMLDivElement | null>,
  rows: HomeRow[],
  jump: (id: string) => void,
  request: () => void,
) {
  const [target, setTarget] = useState<string>();
  useEffect(() => {
    const section = list.current?.closest<HTMLElement>('[data-chat-panel]');
    if (!section) return;
    const go = (event: Event) => {
      const id = (event as CustomEvent).detail;
      if (typeof id === 'string') setTarget(id);
    };
    section.addEventListener('mesa-chat-jump', go);
    return () => section.removeEventListener('mesa-chat-jump', go);
  }, [list]);
  useEffect(() => {
    if (!target) return;
    const found = rows.find(
      (row) =>
        rowId(row) === target ||
        (row.kind === 'worked' && row.items.some((item) => item.id === target)),
    );
    if (found) {
      jump(rowId(found));
      setTarget(undefined);
    } else request();
  }, [target, rows, jump, request]);
}
