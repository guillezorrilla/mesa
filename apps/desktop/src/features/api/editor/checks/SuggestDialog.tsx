import type { ApiCheck, ApiSuggestion } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { Notice } from '@/components/status/Notice';
import { keyOf, maxChecks, problemOf, unseen } from './check';
import { SuggestionRow } from './SuggestionRow';

/** Picks and edits proposed tests. Nothing is added until it is submitted. */
export function SuggestDialog({
  suggestions,
  note,
  status,
  checks,
  add,
  close,
}: {
  suggestions: ApiSuggestion[];
  /** Why the contract proposes nothing. */
  note?: string;
  status: number;
  /** The request's own tests. */
  checks: ApiCheck[];
  add: (checks: ApiCheck[]) => void;
  close: () => void;
}) {
  const room = maxChecks - checks.length;
  // A value often changes between responses, so only its type is picked from the start.
  const [rows, setRows] = useState(() => {
    let left = room;
    return suggestions.map((suggestion) => ({
      suggestion,
      check: suggestion.check,
      picked: suggestion.check.kind !== 'jsonEquals' && left-- > 0,
    }));
  });
  const change = (at: number, patch: { check?: ApiCheck; picked?: boolean }) =>
    setRows(rows.map((row, i) => (i === at ? { ...row, ...patch } : row)));
  const picked = rows.filter((row) => row.picked);
  const added = unseen(picked, checks);
  const over = added.length > room;
  const none = suggestions.length === 0;
  return (
    <ActionDialog
      testId="api-suggest-tests"
      title="Suggested tests"
      size="medium"
      description="Pick those that should always hold, and edit what they expect. This sends nothing."
      note={
        over
          ? `This request has room for ${room} more.`
          : added.length < picked.length
            ? 'Repeated tests are added once.'
            : undefined
      }
      onCancel={close}
      submit={{
        testId: 'api-suggest-add',
        label: `Add ${added.length} ${added.length === 1 ? 'test' : 'tests'}`,
        disabled: added.length === 0 || over || added.some(({ check }) => problemOf(check)),
      }}
      onSubmit={() => {
        add(added.map(({ check }) => check));
        close();
      }}
    >
      {note && <p className="text-muted-foreground text-xs">{note}</p>}
      {status >= 400 && !none && (
        <Notice tone="warning" title={`The last response is HTTP ${status}`}>
          These tests expect the same error next time.
        </Notice>
      )}
      {none ? (
        <CenteredState message="No additional checks suggested for this response." />
      ) : (
        <ul className="divide-y rounded-lg border bg-panel">
          {rows.map(({ suggestion, ...row }, i) => (
            <SuggestionRow
              key={keyOf(suggestion.check)}
              suggestion={suggestion}
              {...row}
              pick={(on) => change(i, { picked: on })}
              change={(next) => change(i, { check: next, picked: true })}
            />
          ))}
        </ul>
      )}
    </ActionDialog>
  );
}
