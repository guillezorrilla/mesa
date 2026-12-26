import { type ReactNode, useState } from 'react';
import { cn } from '@/lib/utils';
import { Button } from '../ui/button';

/** A list showing its first `cap` entries, with Show all and Show fewer when it has more. */
export function CappedList<T>(props: {
  items: readonly T[];
  cap: number;
  /** What the list holds, for its button: "Show all 37 notes". */
  noun: string;
  render: (item: T) => ReactNode;
  className?: string;
  /** The button's own look, where the list is not a card's whole width. */
  buttonClassName?: string;
}) {
  const [all, setAll] = useState(false);
  const more = props.items.length > props.cap;
  return (
    <>
      <ul className={props.className}>
        {(all ? props.items : props.items.slice(0, props.cap)).map(props.render)}
      </ul>
      {more && (
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className={cn('h-7 w-full text-xs text-muted-foreground', props.buttonClassName)}
          onClick={() => setAll(!all)}
        >
          {all ? 'Show fewer' : `Show all ${props.items.length} ${props.noun}`}
        </Button>
      )}
    </>
  );
}
