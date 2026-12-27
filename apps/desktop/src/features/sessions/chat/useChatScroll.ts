import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { HomeRow } from '@/features/bots/activity/homeRows';
import { rowId } from './navigation/history';
import type { ChatRead } from './useChat';

const NEAR = 40;
const ESTIMATE = 104;
const OVERSCAN = 6;
type Anchor = { id: string; offset: number };
type Position = { id: string; count: number };

// All offsets are relative to the transcript, below the paging button and any shared history.
export function useChatScroll(
  { chat, loadingOlder, older, error }: ChatRead,
  newest: string,
  rows: HomeRow[],
) {
  const scroller = useRef<HTMLElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const anchor = useRef<Anchor | undefined>(undefined);
  const sizes = useRef(new Map<string, number>());
  const [position, setPosition] = useState<Position>();
  const [fresh, setFresh] = useState(false);
  const seen = useRef(newest);
  const ids = rows.map(rowId);
  const [kept, setKept] = useState<string[]>([]);
  const [bottomStart, setBottomStart] = useState(0);
  const first = position ? Math.max(0, ids.indexOf(position.id)) : Math.max(0, rows.length - 16);
  const last = position ? first + position.count : rows.length - 1;
  const [measured, setMeasured] = useState(new Map<string, number>());
  const visible: { index: number; gap: number }[] = [];
  let gap = 0;
  for (const [index, id] of ids.entries()) {
    if (
      rows.length < 60 ||
      (index >= first - OVERSCAN && index <= last + OVERSCAN) ||
      kept.includes(id)
    ) {
      visible.push({ index, gap });
      gap = 0;
    } else gap += measured.get(id) ?? ESTIMATE;
  }

  // Retain the actual nodes selected by the reader, including both ends of a multi-row range.
  useEffect(() => {
    const view = scroller.current;
    if (!view) return;
    const doc = view.ownerDocument;
    function retain() {
      const selection = doc.getSelection();
      const next: string[] = [];
      for (const node of view?.querySelectorAll<HTMLElement>('[data-chat-row]') ?? []) {
        if (
          node.contains(doc.activeElement) ||
          (selection && !selection.isCollapsed && selection.containsNode(node, true))
        )
          next.push(node.dataset.chatRow ?? '');
      }
      setKept((old) =>
        old.length === next.length && old.every((id, i) => id === next[i]) ? old : next,
      );
    }
    doc.addEventListener('selectionchange', retain);
    doc.addEventListener('focusin', retain);
    return () => {
      doc.removeEventListener('selectionchange', retain);
      doc.removeEventListener('focusin', retain);
    };
  }, []);

  const readOlder = () => {
    if (chat?.more && !loadingOlder && !error) older();
  };
  const toBottom = () => {
    anchor.current = undefined;
    setPosition(undefined);
    setFresh(false);
    if (scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight;
  };
  const keepBottom = () => {
    if (!anchor.current) toBottom();
  };
  const jump = (id: string, offset = -48) => {
    const index = ids.indexOf(id);
    if (index < 0) return;
    anchor.current = { id, offset };
    setPosition({ id, count: 16 });
  };
  const onScroll = () => {
    const view = scroller.current;
    const el = list.current;
    if (!view || !el) return;
    if (view.scrollHeight - view.scrollTop - view.clientHeight < NEAR) {
      anchor.current = undefined;
      setFresh(false);
      setPosition(undefined);
    } else {
      const top = view.getBoundingClientRect().top - el.getBoundingClientRect().top;
      let y = 0,
        start = -1,
        end = 0;
      for (const [i, id] of ids.entries()) {
        const h = sizes.current.get(id) ?? ESTIMATE;
        if (start < 0 && y + h > top) {
          start = i;
          anchor.current = { id, offset: top - y };
        }
        end = i;
        y += h;
        if (y > top + view.clientHeight) break;
      }
      const id = ids[start];
      if (id)
        setPosition((old) =>
          old?.id === id && old.count === end - start ? old : { id, count: end - start },
        );
    }
    if (view.scrollTop < NEAR) readOlder();
  };

  useLayoutEffect(() => {
    const view = scroller.current;
    const el = list.current;
    if (!view || !el) return;
    const update = () => {
      let changed = false;
      for (const row of el.querySelectorAll<HTMLElement>('[data-chat-row]')) {
        const id = row.dataset.chatRow;
        const height = row.getBoundingClientRect().height;
        if (id && height && height !== sizes.current.get(id)) {
          sizes.current.set(id, height);
          changed = true;
        }
      }
      if (changed) setMeasured(new Map(sizes.current));
      const saved = anchor.current;
      if (!saved) {
        view.scrollTop = view.scrollHeight;
        const top = view.getBoundingClientRect().top;
        const firstVisible = [...el.querySelectorAll<HTMLElement>('[data-chat-row]')].find(
          (node) => node.getBoundingClientRect().bottom > top,
        );
        const id = firstVisible?.dataset.chatRow;
        if (id) setBottomStart(ids.indexOf(id));
        return;
      }
      const index = ids.indexOf(saved.id);
      if (index < 0) {
        // A Run tab or a newly folded group can remove the anchored row.
        toBottom();
        return;
      }

      let y = el.getBoundingClientRect().top - view.getBoundingClientRect().top + view.scrollTop;
      for (const id of ids.slice(0, index)) y += sizes.current.get(id) ?? ESTIMATE;
      const target = y + saved.offset;
      if (Math.abs(view.scrollTop - target) > 0.5) view.scrollTop = target;
    };
    update();
    if (anchor.current && seen.current !== newest && !loadingOlder) setFresh(true);
    seen.current = newest;
    const resized = new ResizeObserver(update);
    resized.observe(view);
    resized.observe(el);
    if (el.parentElement) resized.observe(el.parentElement);
    return () => resized.disconnect();
  });
  return {
    scroller,
    list,
    visible,
    tail: gap,
    first: position ? first : bottomStart,
    atBottom: !position,
    fresh,
    onScroll,
    toBottom,
    keepBottom,
    readOlder,
    jump,
  };
}
