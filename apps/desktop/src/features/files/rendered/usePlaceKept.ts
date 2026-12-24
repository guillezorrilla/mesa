import { type RefObject, useEffectEvent, useLayoutEffect } from 'react';
import type { FileBuffer } from '../tabs/buffer';
import { showLine, topLine } from './sourceOf';

/**
 * Starts the rendered text at the line its source was scrolled to, and keeps the line now at the
 * top for the source to start at (CodeEditor). What it gives back is run at each scroll.
 */
export function usePlaceKept(props: {
  scroller: RefObject<HTMLElement | null>;
  article: RefObject<HTMLElement | null>;
  text: string;
  buffer: FileBuffer;
}) {
  const { scroller, article, text, buffer } = props;
  const start = useEffectEvent(() => {
    const line = buffer.top.current ?? buffer.view.current?.viewState.firstPosition.lineNumber;
    if (line && line > 1 && article.current) showLine(article.current, text, line);
  });
  useLayoutEffect(() => start(), []);
  return () => {
    if (scroller.current && article.current)
      buffer.top.current = topLine(scroller.current, article.current, text);
  };
}
