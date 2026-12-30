import type { TreeRow } from '@mesa/core';
import { WAITING_STATES } from '@mesa/core/browser';
import { PendingPromptCard } from './PendingPromptCard';

/** Whether `row` waits on a person's answer to a prompt Mesa can read. */
export const awaitsAnswer = (row?: TreeRow) =>
  Boolean(row?.managed && WAITING_STATES.has(row.lastState.state));

/**
 * The selected session's pending prompt while it waits on a person (CONTEXT.md, Pending prompt);
 * read again for each new one, whose hook moves the state's time.
 */
export function PromptCard(props: {
  row?: TreeRow;
  quiet?: boolean;
  onTerminal?: () => void;
  className?: string;
}) {
  const { row } = props;
  if (!row || !awaitsAnswer(row)) return null;
  return (
    <PendingPromptCard
      key={`${row.id}:${row.lastState.at}`}
      quiet={props.quiet}
      session={row.id}
      onTerminal={props.onTerminal}
      className={props.className}
    />
  );
}
