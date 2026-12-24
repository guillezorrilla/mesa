import { type UIEvent, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { ChatRead } from './useChat';

/** How near an end of the list counts as at it, in pixels. */
const NEAR = 40;

/**
 * Where a chat is scrolled: it opens at the bottom and stays there as `newest` changes; scrolled up
 * it holds still and `fresh` says something came; at the top it reads further back and keeps its place.
 */
export function useChatScroll(
  { chat, loadingOlder, older }: Pick<ChatRead, 'chat' | 'loadingOlder' | 'older'>,
  newest: string,
) {
  const scroller = useRef<HTMLDivElement>(null);
  const atBottom = useRef(true);
  /** How far from the bottom the view was when it asked for older messages, to stay there. */
  const fromBottom = useRef<number>(undefined);
  const [fresh, setFresh] = useState(false);
  const seen = useRef(newest);
  useLayoutEffect(() => {
    const view = scroller.current;
    if (!view) return;
    if (fromBottom.current !== undefined) {
      if (loadingOlder) return;
      view.scrollTop = view.scrollHeight - fromBottom.current;
      fromBottom.current = undefined;
    } else if (atBottom.current) view.scrollTop = view.scrollHeight;
    else if (newest !== seen.current) setFresh(true);
    seen.current = newest;
  }, [newest, loadingOlder]);
  // The worker chips and cards under the messages come later, and take height from them.
  useEffect(() => {
    const view = scroller.current;
    if (!view) return;
    const resized = new ResizeObserver(() => {
      if (atBottom.current) view.scrollTop = view.scrollHeight;
    });
    resized.observe(view);
    return () => resized.disconnect();
  }, []);
  const toBottom = () => {
    const view = scroller.current;
    if (view) view.scrollTop = view.scrollHeight;
    atBottom.current = true;
    setFresh(false);
  };
  const readOlder = () => {
    const view = scroller.current;
    if (!view || !chat?.more || fromBottom.current !== undefined) return;
    fromBottom.current = view.scrollHeight - view.scrollTop;
    older();
  };
  /** Something above took its height: the bottom is kept if the view was there. */
  const keepBottom = () => {
    if (atBottom.current) toBottom();
  };
  const onScroll = (event: UIEvent<HTMLDivElement>) => {
    const view = event.currentTarget;
    atBottom.current = view.scrollHeight - view.scrollTop - view.clientHeight < NEAR;
    if (atBottom.current) setFresh(false);
    if (view.scrollTop < NEAR) readOlder();
  };
  return { scroller, fresh, onScroll, toBottom, keepBottom, readOlder };
}
