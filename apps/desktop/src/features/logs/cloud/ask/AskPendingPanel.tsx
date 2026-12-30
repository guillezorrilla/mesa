import { useEffect, useRef } from 'react';
import { Spinner } from '@/components/status/Spinner';
import { AskText } from './AskText';

/**
 * The turn being answered: the question, and the answer as it streams in, kept in view, or what
 * the run is doing while nothing has come yet.
 */
export function AskPendingPanel(props: { question: string; text: string }) {
  const turn = useRef<HTMLLIElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each new piece of the answer scrolls it into view
  useEffect(() => {
    turn.current?.scrollIntoView?.({ block: 'end' });
  }, [props.text]);
  return (
    <li ref={turn} className="grid grid-cols-[minmax(0,1fr)] gap-2" aria-busy="true">
      <p className="justify-self-end rounded-lg bg-muted px-3 py-1.5 text-sm [overflow-wrap:anywhere]">
        {props.question}
      </p>
      {props.text ? (
        <div>
          <AskText text={props.text} />
          <span
            aria-hidden
            className="mt-1 inline-block h-3.5 w-1.5 animate-pulse bg-foreground/60 align-middle"
          />
        </div>
      ) : (
        <p className="flex items-center gap-2 text-xs text-muted-foreground">
          <Spinner className="size-3.5" />
          Reading the range, its errors and the code
        </p>
      )}
    </li>
  );
}
