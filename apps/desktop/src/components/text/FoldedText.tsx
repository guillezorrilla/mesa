import { cn } from '@/lib/utils';
import { Button } from '../ui/button';

/** Past six lines (line-clamp-6), or this many characters that wrap past them, the text folds. */
const FOLD_LINES = 6;
const FOLD_CHARS = 600;

/**
 * A block of text that folds to six lines until Show all; nothing for empty text. The caller holds
 * `all` (whether it shows whole), so it outlives this block when that unmounts.
 */
export function FoldedText(props: {
  text: string;
  all: boolean;
  onAll: (all: boolean) => void;
  testId?: string;
}) {
  if (!props.text) return null;
  const long = props.text.split('\n').length > FOLD_LINES || props.text.length > FOLD_CHARS;
  return (
    <>
      <p
        data-testid={props.testId}
        className={cn('whitespace-pre-wrap break-words', long && !props.all && 'line-clamp-6')}
      >
        {props.text}
      </p>
      {long && (
        <Button
          size="xs"
          variant="ghost"
          className="justify-self-start"
          onClick={() => props.onAll(!props.all)}
        >
          {props.all ? 'Fold' : 'Show all'}
        </Button>
      )}
    </>
  );
}
