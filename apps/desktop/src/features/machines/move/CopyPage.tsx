import type { MachineMove, MachineMovePlan } from '@mesa/core';
import { formatBytes, upperFirst } from '@mesa/core/browser';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { StepLine } from '@/components/steps/StepLine';
import type { StepState } from '@/components/steps/StepMark';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { MachinePage } from '../dialog/MachinePage';
import { MoveTick } from './MoveTick';
import { idOf, partsLine, projectsLine } from './moveText';
import type { CopyState } from './useCopy';

/** The copy, from the check to the last file. It stops only for what the person decides; closed, it goes on. */
export function CopyPage(props: {
  name: string;
  choice: MachineMoveChoice | undefined;
  /** None when another window began the copy. */
  state: CopyState | undefined;
  /** The copy that runs, as the journal has it. */
  move: MachineMove | undefined;
  /** What stopped the files on their way. */
  error: string | undefined;
  onDecide: (take: string[]) => void;
  onAgain: () => void;
  onBack: () => void;
  onClose: () => void;
}) {
  const { name, choice, state, error } = props;
  const progress = props.move?.progress;
  const copies = !state || state.at === 'copy';
  const plan = state && 'plan' in state ? state.plan : undefined;
  const parts = choice ? partsLine(choice.without) : '';
  const running: StepState = error ? 'failed' : 'now';
  // The projects go between the other parts, whose last are the settings.
  const project = !parts || progress?.at.startsWith('project:');
  const projectsDone = progress?.at === 'settings';
  const why = (message: string | undefined) => (
    <>
      <ErrorLine className="[overflow-wrap:anywhere]">{message}</ErrorLine>
      <Button size="sm" variant="outline" onClick={props.onAgain}>
        Try again
      </Button>
    </>
  );
  return (
    <MachinePage
      title={`Copying to ${name}`}
      line="You can go on working on this Mac."
      foot={
        <div className="flex items-center justify-end gap-3">
          {copies && !error && progress && (
            <Muted size="xs" role="status" className="tabular-nums">
              {formatBytes(progress.done)} of {formatBytes(progress.all)}
            </Muted>
          )}
          {copies && !error ? (
            <Button variant="outline" onClick={props.onClose}>
              Close, and let it go on
            </Button>
          ) : (
            <Button variant="outline" onClick={props.onBack}>
              Stop
            </Button>
          )}
        </div>
      }
    >
      <ul className="space-y-4" aria-live="polite">
        <StepLine
          state={state?.at === 'check' ? 'now' : state?.at === 'stopped' ? 'failed' : 'done'}
          title="Check what goes"
          line={
            state?.at === 'check' &&
            'Mesa reads every file first. Large projects take a few minutes.'
          }
        >
          {state?.at === 'stopped' && why(state.message)}
        </StepLine>
        {plan && plan.asks.length > 0 && (
          <StepLine
            state={state?.at === 'asks' ? 'asks' : 'done'}
            title={
              plan.asks.length === 1 ? 'A file that may hold keys' : 'Files that may hold keys'
            }
          >
            {state?.at === 'asks' && <Asks asks={plan.asks} onDecide={props.onDecide} />}
          </StepLine>
        )}
        {choice && choice.projects.length > 0 && (
          <StepLine
            state={!copies ? 'todo' : projectsDone ? 'done' : project ? running : 'todo'}
            title={`Copy ${projectsLine(choice)}`}
            line="Whole folders, with git history and changes not committed yet."
          >
            {error && project && why(error)}
          </StepLine>
        )}
        {parts && (
          <StepLine
            state={!copies || (error && project) ? 'todo' : running}
            title={`Copy ${parts}`}
          >
            {error && copies && !project && why(error)}
          </StepLine>
        )}
        <StepLine
          state="todo"
          title="Compare every file"
          line="Nothing is removed from this Mac."
        />
      </ul>
    </MachinePage>
  );
}

/** One file is two buttons; more are a list, where each stays unless it is ticked. */
function Asks(props: { asks: MachineMovePlan['asks']; onDecide: (take: string[]) => void }) {
  const { asks, onDecide } = props;
  const [take, setTake] = useState<string[]>([]);
  const [only] = asks;
  if (asks.length === 1 && only)
    return (
      <>
        <p className="text-sm [overflow-wrap:anywhere]">
          <span className="font-medium">{only.title}</span>: {only.why}.
        </p>
        <div className="flex gap-2">
          <Button size="sm" onClick={() => onDecide([])}>
            Leave it here
          </Button>
          <Button size="sm" variant="outline" onClick={() => onDecide([only.key])}>
            Copy it too
          </Button>
        </div>
      </>
    );
  return (
    <>
      <div className="max-h-60 divide-y overflow-y-auto rounded-lg border">
        {asks.map(({ key, title, why }) => (
          <MoveTick
            key={key}
            id={idOf(key)}
            title={title}
            line={`${upperFirst(why)}. It stays here unless you tick it.`}
            on={take.includes(key)}
            onChange={(on) => setTake(on ? [...take, key] : take.filter((own) => own !== key))}
          />
        ))}
      </div>
      <Button size="sm" onClick={() => onDecide(take)}>
        {take.length ? `Copy ${take.length} of them too` : 'Leave them here'}
      </Button>
    </>
  );
}
