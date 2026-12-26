import katex from 'katex';
import { useLayoutEffect, useRef } from 'react';
import 'katex/dist/katex.min.css';

export function Equation({ text, display }: { text: string; display: boolean }) {
  const host = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    if (host.current)
      katex.render(text, host.current, {
        displayMode: display,
        trust: false,
        throwOnError: false,
        maxSize: 20,
        maxExpand: 500,
      });
  }, [text, display]);
  return <span ref={host} className={display ? 'block overflow-x-auto' : undefined} />;
}
