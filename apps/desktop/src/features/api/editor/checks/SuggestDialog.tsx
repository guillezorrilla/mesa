import type { ApiCheck, ApiSuggestion } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { Notice } from '@/components/status/Notice';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { keyOf } from './check';

/** Picks from what the last response already passes. Nothing is added until it is submitted. */
export function SuggestDialog({
  suggestions,
  status,
  room,
  add,
  close,
}: {
  suggestions: ApiSuggestion[];
  status: number;
  room: number;
  add: (checks: ApiCheck[]) => void;
  close: () => void;
}) {
  // A value often changes between responses, so only its type is picked from the start.
  const [picked, setPicked] = useState(() =>
    suggestions
      .filter(({ check }) => check.kind !== 'jsonEquals')
      .slice(0, room)
      .map(({ check }) => check),
  );
  const over = picked.length > room;
  const none = suggestions.length === 0;
  return (
    <ActionDialog
      testId="api-suggest-tests"
      title="Suggested tests"
      size="medium"
      description="Each one passes on the last response. Pick those that should always hold."
      note={over ? `This request has room for ${room} more.` : undefined}
      onCancel={close}
      submit={{
        testId: 'api-suggest-add',
        label: `Add ${picked.length} ${picked.length === 1 ? 'test' : 'tests'}`,
        disabled: picked.length === 0 || over,
      }}
      onSubmit={() => {
        add(picked);
        close();
      }}
    >
      {status >= 400 && !none && (
        <Notice tone="warning" title={`The last response is HTTP ${status}`}>
          These tests expect the same error next time.
        </Notice>
      )}
      {none ? (
        <CenteredState message="No additional checks suggested for this response." />
      ) : (
        <ul className="divide-y rounded-lg border bg-panel">
          {suggestions.map(({ check, outcome }) => (
            <li key={keyOf(check)}>
              <Label className="items-start gap-3 px-3 py-2 font-normal">
                <Checkbox
                  checked={picked.includes(check)}
                  onCheckedChange={(on) =>
                    setPicked(on === true ? [...picked, check] : picked.filter((c) => c !== check))
                  }
                />
                <span className="grid min-w-0 flex-1 gap-1 [overflow-wrap:anywhere]">
                  <span>{outcome.label}</span>
                  <span className="text-muted-foreground text-xs">
                    Last response: <span className="font-mono">{outcome.actual}</span>
                  </span>
                </span>
              </Label>
            </li>
          ))}
        </ul>
      )}
    </ActionDialog>
  );
}
