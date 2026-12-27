import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { HomeRow } from '@/features/bots/activity/homeRows';
import { rowId, rowText } from './history';

type Match = { id: string; start: number; text: string; occurrence: number };

function matches(rows: HomeRow[], query: string) {
  const hits: Match[] = [];
  if (!query) return hits;
  const needle = query.toLowerCase();
  for (const row of rows) {
    const text = rowText(row);
    const haystack = text.toLowerCase();
    let occurrence = 0;
    for (
      let start = haystack.indexOf(needle);
      start >= 0;
      start = haystack.indexOf(needle, start + needle.length)
    ) {
      hits.push({ id: rowId(row), start, text, occurrence: occurrence++ });
    }
  }
  return hits;
}

export function useChatFind(
  rows: HomeRow[],
  list: RefObject<HTMLDivElement | null>,
  jump: (id: string, offset?: number) => void,
  open: boolean,
  show: (on: boolean) => void,
) {
  const input = useRef<HTMLInputElement>(null);
  const previous = useRef<HTMLElement | null>(null);
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const hits = matches(rows, query);
  const at = index < hits.length ? index : 0;
  const current = hits[at];
  const id = current?.id;
  const occurrence = current?.occurrence;
  const begin = () => {
    if (!open) previous.current = list.current?.ownerDocument.activeElement as HTMLElement | null;
    show(true);
    input.current?.focus();
    input.current?.select();
  };
  const close = () => {
    show(false);
    setQuery('');
    setIndex(0);
    previous.current?.focus({ preventScroll: true });
  };
  useEffect(() => {
    const section = list.current?.closest<HTMLElement>('[data-chat-panel]');
    if (!section) return;
    const key = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        begin();
      } else if (open && e.key === 'Escape' && !e.isComposing) {
        e.preventDefault();
        e.stopPropagation();
        close();
      }
    };
    section.addEventListener('keydown', key);
    return () => section.removeEventListener('keydown', key);
  });
  // Only an explicit search change moves the reader, never a token or a resize.
  // biome-ignore lint/correctness/useExhaustiveDependencies: jump is a command, not a trigger.
  useLayoutEffect(() => {
    if (id) jump(id);
  }, [id, query, occurrence]);

  // CSS highlights leave selection and React's text nodes intact. The snippet also
  // exposes matches in folded tools, URLs and Markdown source absent from the DOM.
  const placed = useRef<string | undefined>(undefined);
  useLayoutEffect(() => {
    if (!query) {
      placed.current = undefined;
      return;
    }
    if (!list.current || !globalThis.CSS?.highlights || typeof Highlight === 'undefined') return;
    const all = new Highlight(),
      active = new Highlight();
    const doc = list.current.ownerDocument;
    const needle = query.toLowerCase();
    for (const row of list.current.querySelectorAll<HTMLElement>('[data-chat-row]')) {
      const walker = doc.createTreeWalker(row, NodeFilter.SHOW_TEXT);
      let n = 0;
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        if (node.parentElement?.closest('time,.sr-only,button[aria-label]')) continue;
        const text = node.nodeValue?.toLowerCase() ?? '';
        for (
          let start = text.indexOf(needle);
          start >= 0;
          start = text.indexOf(needle, start + needle.length)
        ) {
          const range = doc.createRange();
          if (start + query.length > (node.nodeValue?.length ?? 0)) break;
          range.setStart(node, start);
          range.setEnd(node, start + query.length);
          if (row.dataset.chatRow === id && n++ === occurrence) {
            active.add(range);
            const key = JSON.stringify([id, occurrence, query]);
            const view = list.current.closest('[data-scroller]');
            if (key !== placed.current && view) {
              const rect = range.getBoundingClientRect();
              const frame = view.getBoundingClientRect();
              if (
                id &&
                rect.height &&
                rect.top - row.getBoundingClientRect().top > frame.height - 96
              )
                jump(id, rect.top - row.getBoundingClientRect().top - frame.height / 2);
              placed.current = key;
            }
          } else all.add(range);
        }
      }
    }
    CSS.highlights.set('chat-match', all);
    CSS.highlights.set('chat-current', active);
    return () => {
      CSS.highlights.delete('chat-match');
      CSS.highlights.delete('chat-current');
    };
  });
  return {
    input,
    begin,
    close,
    query,
    current,
    count: hits.length,
    index: at,
    change: (q: string) => {
      setQuery(q);
      setIndex(0);
    },
    step: (by: number) => {
      if (hits.length) setIndex((at + by + hits.length) % hits.length);
    },
  };
}
