import type { AskOwn, CloudAsk, CloudLogEntry } from '@mesa/core';
import { PanelRightClose, SquareArrowOutUpRight, SquarePen } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { AskComposerField } from './AskComposerField';
import { AskDialogs } from './AskDialogs';
import { AskPendingPanel } from './AskPendingPanel';
import { AskTurnPanel } from './AskTurnPanel';
import { askInvestigations } from './askInvestigations';
import type { useLogAsk } from './useLogAsk';

/**
 * An agent beside the Explorer (CONTEXT.md, Ask (logs)): a kept conversation whose context is the
 * query and a sample of matching logs, or the selected entries, the answer streaming in; answers cite
 * entries that highlight in the results, a suggested query has Apply query, and each shows its
 * model, time and cost with Fix in session; Open in a session carries the conversation on in a
 * project the person picks; quick investigations; masking and the first prod Ask's confirmation stay.
 */
export function AskPanel(props: {
  filters: CloudFilters;
  conversation: CloudAsk | undefined;
  /** How many entries are. */
  selected: number;
  ask: ReturnType<typeof useLogAsk>;
  onQuestion: (question: string) => Promise<boolean>;
  /** The selected entry the company or user investigation reads its field from. */
  entry?: CloudLogEntry;
  draft?: string;
  onNew: () => void;
  onCite: (id: string) => void;
  onApply: (query: string) => void;
  onRunOwn: (own: AskOwn) => void;
  onSaveView: (own: AskOwn) => void;
  onCarry: (conversation: string) => void;
  /** Fix in session from an answer: in the project whose code it read, else one the person picks. */
  onFix: (conversation: string, code?: string) => void;
  onClose: () => void;
}) {
  const { ask } = props;
  const turns = props.conversation?.turns ?? [];
  return (
    <aside aria-label={ask.name} className="flex h-full min-h-0 min-w-0 flex-col border-l bg-panel">
      <header className="flex items-center gap-1 border-b px-3 py-2">
        <span className="text-sm font-semibold">{ask.name}</span>
        <span className="truncate text-[11px] text-muted-foreground">
          {props.conversation
            ? `${turns.length} ${turns.length === 1 ? 'turn' : 'turns'}`
            : 'new conversation'}
        </span>
        {props.conversation && (
          <IconButton
            label="Open in a session"
            icon={SquareArrowOutUpRight}
            className="ml-auto"
            onClick={() => props.conversation && props.onCarry(props.conversation.id)}
          />
        )}
        <IconButton
          label="New conversation"
          icon={SquarePen}
          className={props.conversation ? undefined : 'ml-auto'}
          onClick={props.onNew}
        />
        <IconButton label={`Close ${ask.name}`} icon={PanelRightClose} onClick={props.onClose} />
      </header>
      <ol
        aria-label="Conversation"
        className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)] content-start gap-5 overflow-y-auto p-3"
      >
        {turns.map((turn, i) => (
          <AskTurnPanel
            // biome-ignore lint/suspicious/noArrayIndexKey: a conversation's turns only grow
            key={i}
            turn={turn}
            onCite={props.onCite}
            onApply={props.onApply}
            onRunOwn={props.onRunOwn}
            onSaveView={props.onSaveView}
            onFix={() => props.conversation && props.onFix(props.conversation.id, turn.code)}
          />
        ))}
        {ask.asking && <AskPendingPanel question={ask.asking.question} text={ask.asking.text} />}
        {!turns.length && !ask.asking && (
          <Muted size="xs">
            {ask.name} reads recent logs matching your filters. Select entries to ask about them: it
            gets them whole, with their trace and what their service logged around them.
          </Muted>
        )}
      </ol>
      <AskComposerField
        busy={ask.busy}
        selected={props.selected}
        draft={props.draft}
        investigations={askInvestigations(props.filters, props.entry)}
        onInvestigate={(investigation) => void ask.ask(investigation.question, investigation.over)}
        onAsk={props.onQuestion}
      />
      <AskDialogs ask={ask} />
    </aside>
  );
}
