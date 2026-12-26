import { crewTitle, modelLabel, reportedState, sendable, stoppable } from '@mesa/core/browser';
import { ArrowUpRight, MessageSquare } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { Muted } from '@/components/text/Muted';
import { useBotsContext } from '@/features/bots/useBots';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { useNavigate } from '@/lib/window/useNavigate';
import { type CrewCard, coordinatorWords, PHASE_STATE, phaseWords } from '../../crew/crewPlan';
import { StopWorkerButton } from '../../crew/StopWorkerButton';
import { WorkerMessageField } from '../../crew/WorkerMessageField';
import { StateIcon } from '../../state/StateIcon';
import { stateTone } from '../../state/stateTone';
import type { CrewChatValue } from './CrewChat';

/** One worker's row on its start card: what the Crew card says of it, on one line, with Open, Message and Stop. */
export function WorkerStartRow(props: { card: CrewCard; actions: CrewChatValue['actions'] }) {
  const now = useNow();
  const { card, actions } = props;
  const [composing, setComposing] = useState(false);
  const worker = card.worker;
  if (!worker) return null;
  const state = PHASE_STATE[card.phase];
  const coordinator = coordinatorWords(worker);
  return (
    <li data-testid="worker-start-row" data-known="true" className="grid gap-1.5 px-2 py-1.5">
      <div className="flex min-w-0 items-center gap-2.5">
        <StateIcon state={state} className="size-4" />
        <button
          type="button"
          className="truncate text-left font-medium text-sm hover:underline focus-visible:outline-2 focus-visible:outline-ring"
          onClick={() => actions.select(worker.id)}
        >
          {card.title}
        </button>
        <span className="shrink-0 rounded-full border px-2 text-muted-foreground text-xs">
          {[worker.agent, worker.model && modelLabel(worker.model)].filter(Boolean).join(' · ')}
        </span>
        <span
          data-testid="worker-start-state"
          className={cn('max-w-1/2 shrink-0 truncate text-xs', stateTone(state).ink)}
        >
          {phaseWords(card, now)}
        </span>
        <span className="ml-auto flex shrink-0 items-center">
          <IconButton
            label={`Open ${card.title}`}
            icon={ArrowUpRight}
            size="icon-xs"
            onClick={() => actions.select(worker.id)}
          />
          <IconButton
            label={`Message ${card.title}`}
            icon={MessageSquare}
            size="icon-xs"
            aria-pressed={composing}
            disabled={!sendable(worker)}
            onClick={() => setComposing((open) => !open)}
          />
          <StopWorkerButton
            title={card.title}
            disabled={!stoppable(worker)}
            onStop={() => actions.stop(worker.id)}
          />
        </span>
        {worker.diff && <Stat className="shrink-0 text-[11px]" {...worker.diff} />}
      </div>
      {coordinator && (
        <Muted size="xs" data-testid="worker-start-coordinator" className="ml-6.5 truncate">
          {coordinator}
        </Muted>
      )}
      {composing && (
        <WorkerMessageField
          title={card.title}
          kind="message"
          className="ml-6.5"
          onSend={(text, form) => {
            actions.send(worker.id, text, form);
            setComposing(false);
          }}
        />
      )}
    </li>
  );
}

/** A started worker the crew does not hold: its name while its session is there, else its id. */
export function GoneWorkerRow(props: { id: string; known: boolean }) {
  const navigate = useNavigate();
  const row = useBotsContext()?.sessions.find(({ id }) => id === props.id);
  return (
    <li
      data-testid="worker-start-row"
      data-known="false"
      className="flex items-center gap-2.5 px-2 py-1.5 text-sm"
    >
      <StateIcon state={row ? reportedState(row) : 'stopped'} className="size-4" />
      {row ? (
        <button
          type="button"
          className="truncate text-left font-medium hover:underline focus-visible:outline-2 focus-visible:outline-ring"
          onClick={() => navigate?.({ kind: 'session', id: row.id })}
        >
          {crewTitle(row)}
        </button>
      ) : (
        <code className="font-mono text-xs">{props.id}</code>
      )}
      {props.known && <Muted size="xs">Not in this crew any more</Muted>}
    </li>
  );
}
