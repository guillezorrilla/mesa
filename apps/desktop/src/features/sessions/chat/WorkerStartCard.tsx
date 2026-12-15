import { modelLabel, sendable, stoppable } from '@mesa/core/browser';
import { ArrowUpRight, MessageSquare, Square, Users } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/IconButton';
import { Muted } from '@/components/Muted';
import { Stat } from '@/components/Stat';
import { cn } from '@/lib/utils';
import { StateIcon } from '../StateIcon';
import { type CrewCard, coordinatorWords, PHASE_STATE, phaseWords } from '../selected/crewPlan';
import { StopWorkerDialog } from '../selected/StopWorkerDialog';
import { WorkerMessageField } from '../selected/WorkerMessageField';
import { stateTone } from '../stateTone';
import { useCrewChat } from './CrewChat';

/**
 * A `mesa worker` call in a coordinator's chat (#1350, design C): one card per call, a row per
 * worker it started, each live from the crew: state, title, agent and model, diff counts, and
 * Open, Message and Stop, from the Crew card's parts. A worker the crew no longer holds (removed,
 * or not this session's) shows its id only.
 */
export function WorkerStartCard(props: { workers: readonly string[]; command: string }) {
  const crew = useCrewChat();
  const count = props.workers.length;
  return (
    <li className="flex">
      <section
        aria-label="Workers started"
        data-testid="worker-start-card"
        className="w-full overflow-hidden rounded-lg border bg-card"
      >
        <header className="flex min-w-0 items-center gap-2 border-b px-3 py-2">
          <Users aria-hidden className="size-4 shrink-0 text-state-working" />
          <span className="font-medium text-sm">
            Started {count} {count === 1 ? 'worker' : 'workers'}
          </span>
          <code
            className="ml-auto truncate font-mono text-muted-foreground text-xs"
            title={props.command}
          >
            {props.command}
          </code>
        </header>
        <ul className="grid gap-0.5 p-1.5">
          {props.workers.map((id) => {
            const card = crew?.cards.find((each) => each.worker?.id === id);
            return card ? (
              <WorkerRow key={id} card={card} />
            ) : (
              <li
                key={id}
                data-testid="worker-start-row"
                data-known="false"
                className="flex items-center gap-2.5 px-2 py-1.5 text-sm"
              >
                <StateIcon state="stopped" className="size-4" />
                <code className="font-mono text-xs">{id}</code>
                {crew?.crew.data && <Muted size="xs">Not in this crew any more</Muted>}
              </li>
            );
          })}
        </ul>
      </section>
    </li>
  );
}

/** One worker's row on its start card: what the Crew card says of it, on one line. */
function WorkerRow(props: { card: CrewCard }) {
  const { card } = props;
  const crew = useCrewChat();
  const [composing, setComposing] = useState(false);
  const [stopping, setStopping] = useState(false);
  const worker = card.worker;
  if (!crew || !worker) return null;
  const { actions } = crew;
  const state = PHASE_STATE[card.phase];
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
          className={cn('truncate text-xs', stateTone(state).ink)}
        >
          {phaseWords(card, Date.now())}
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
          <IconButton
            label={`Stop ${card.title}`}
            icon={Square}
            size="icon-xs"
            disabled={!stoppable(worker)}
            onClick={() => setStopping(true)}
          />
        </span>
        {worker.diff && <Stat className="shrink-0 text-[11px]" {...worker.diff} />}
      </div>
      {coordinatorWords(worker) && (
        <Muted size="xs" data-testid="worker-start-coordinator" className="ml-6.5 truncate">
          {coordinatorWords(worker)}
        </Muted>
      )}
      {composing && (
        <WorkerMessageField
          title={card.title}
          className="ml-6.5"
          onSend={(text, form) => {
            actions.send(worker.id, text, form);
            setComposing(false);
          }}
        />
      )}
      {stopping && (
        <StopWorkerDialog
          title={card.title}
          onStop={() => {
            actions.stop(worker.id);
            setStopping(false);
          }}
          onCancel={() => setStopping(false)}
        />
      )}
    </li>
  );
}
