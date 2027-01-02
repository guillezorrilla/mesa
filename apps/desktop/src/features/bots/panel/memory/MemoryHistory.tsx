import type { MemoryChange } from '@mesa/core';
import { factOf, tidied } from '@mesa/core/browser';
import { CappedList } from '@/components/lists/CappedList';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { stamp } from '../../when';

const DID = { added: 'added a line', edited: 'changed a line', removed: 'removed a line' };
const BECAME = { merged: 'Merged into', replaced: 'Replaced by', moved: 'Moved to the archive' };

/** The newest changes, each with its Undo: a tidy-up is one change. */
export function MemoryHistory(props: {
  bot: string;
  changes: readonly MemoryChange[];
  disabled: boolean;
  onUndo: (id: string) => Promise<void>;
}) {
  const now = useNow();
  if (!props.changes.length)
    return <Muted>No change yet. Each one shows here and can be undone.</Muted>;
  return (
    <ul aria-label="History" className="space-y-4">
      {props.changes.map((change) => {
        const { id, at, how, by, undone } = change;
        const title =
          how === 'tidied' ? 'Tidied up' : `${by === 'person' ? 'You' : props.bot} ${DID[how]}`;
        return (
          <li key={id} className="text-sm">
            <div className="flex items-center gap-2">
              <p className="min-w-0 flex-1 font-medium">
                {title}
                <span className="ml-2 font-normal text-muted-foreground text-xs">
                  {stamp(at, now)}
                </span>
              </p>
              {undone ? (
                <Muted size="xs">Undone</Muted>
              ) : (
                <Button
                  size="xs"
                  variant="outline"
                  aria-label={`Undo: ${title}, ${stamp(at, now)}`}
                  disabled={props.disabled}
                  onClick={() => void props.onUndo(id)}
                >
                  Undo
                </Button>
              )}
            </div>
            {how === 'tidied' ? <Tidied change={change} /> : <Changed change={change} />}
          </li>
        );
      })}
    </ul>
  );
}

function Changed({ change }: { change: MemoryChange }) {
  return (
    <>
      {change.took.map(({ text }) => (
        <Muted key={text} className="break-words line-through">
          {factOf(text)}
        </Muted>
      ))}
      {change.gave.map((line) => (
        <p key={line} className="break-words">
          {factOf(line)}
        </p>
      ))}
    </>
  );
}

function Tidied({ change }: { change: MemoryChange }) {
  return (
    <>
      <Muted size="xs">{tidied(change)}</Muted>
      <CappedList
        items={change.took.map((took, at) => ({ ...took, at }))}
        cap={4}
        noun="lines"
        className="mt-1.5 space-y-2"
        render={({ at, text, how, to }) => (
          <li key={at}>
            <p className="break-words">{factOf(text)}</p>
            <Muted size="xs" className="break-words">
              {BECAME[how as keyof typeof BECAME]}
              {to && `: ${factOf(to)}`}
            </Muted>
          </li>
        )}
      />
    </>
  );
}
