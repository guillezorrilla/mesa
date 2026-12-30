import type { ApiCheck, ApiOutcome } from '@mesa/core/browser';
import { Plus } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { CheckRow } from './CheckRow';
import { checkOf, maxChecks } from './check';

/** A request's checks, one open for editing at a time, and Add check under them. */
export function CheckList({
  checks,
  outcomes,
  change,
}: {
  checks: ApiCheck[];
  /** What each check gave, by its place. */
  outcomes: (ApiOutcome | undefined)[];
  change: (checks: ApiCheck[]) => void;
}) {
  const [editing, setEditing] = useState<number>();
  return (
    <div className="divide-y rounded-lg border">
      {checks.length > 0 && (
        <ul className="divide-y">
          {checks.map((check, i) => (
            <CheckRow
              // biome-ignore lint/suspicious/noArrayIndexKey: Editable checks may be identical.
              key={i}
              check={check}
              n={i + 1}
              outcome={outcomes[i]}
              editing={editing === i}
              edit={(on) => setEditing(on ? i : undefined)}
              change={(next) => change(checks.map((c, j) => (i === j ? next : c)))}
              remove={() => {
                // The rows after this one move up, and the open one with them.
                if (editing !== undefined && editing >= i)
                  setEditing(editing === i ? undefined : editing - 1);
                change(checks.filter((_, j) => i !== j));
              }}
            />
          ))}
        </ul>
      )}
      <Button
        type="button"
        size="sm"
        variant="ghost"
        className="m-0.5"
        disabled={checks.length >= maxChecks}
        onClick={() => {
          setEditing(checks.length);
          change([...checks, checkOf(checks.length ? 'jsonType' : 'status')]);
        }}
      >
        <Plus aria-hidden />
        Add check
      </Button>
    </div>
  );
}
