import type { TextRange } from '@mesa/core';
import { cn } from '@/lib/utils';

/** A text with the parts a search matched marked: `letters` for a few scattered in a name. */
export function MarkedText(props: {
  text: string;
  ranges?: readonly TextRange[];
  letters?: boolean;
}) {
  const { text, ranges = [] } = props;
  return (
    <>
      {ranges.map(([start, end], index) => (
        <span key={start}>
          {text.slice(ranges[index - 1]?.[1] ?? 0, start)}
          <mark
            className={cn(
              'text-inherit',
              props.letters
                ? 'bg-transparent font-semibold underline decoration-state-working decoration-2 underline-offset-2'
                : 'rounded-[2px] bg-state-waiting/35',
            )}
          >
            {text.slice(start, end)}
          </mark>
        </span>
      ))}
      {text.slice(ranges.at(-1)?.[1] ?? 0)}
    </>
  );
}
