import type { MachineMove, MachineMovePlan } from '@mesa/core';
import { formatBytes, upperFirst } from '@mesa/core/browser';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { StepLine } from '@/components/steps/StepLine';
import type { StepState } from '@/components/steps/StepMark';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { MachinePage } from '../../dialog/MachinePage';
import { useHold } from '../../dialog/useHold';
import { MoveTick } from '../MoveTick';
import { idOf, stepsOf, stepText } from '../moveText';
import { useBeats } from './useBeats';
import type { CopyState } from './useCopy';

/** The copy, from the check to the last file. It stops only for what the person decides; closed, it goes on. */
export function CopyPage(props: {
  name: string;
  choice: MachineMoveChoice | undefined;
  /** None when another window began the copy. */
  state: CopyState | undefined;
  /** The copy that runs, as the journal has it. */
  move: MachineMove | undefined;
  /** It ended just now, and all went well. */
  arrived: boolean;
  /** What stopped the files on their way. */
  error: string | undefined;
  onDecide: (take: string[]) => void;
  onAgain: () => void;
  onBack: () => void;
  onNext: () => void;
  onClose: () => void;
}) {
  const { name, choice, state, move, arrived, error } = props;
  const copies = !state || state.at === 'copy';
  const plan = state && 'plan' in state ? state.plan : undefined;
  // Until this copy is in the journal, what is there is of an earlier one.
  const copying = move?.state === 'copying';
  const [begun, setBegun] = useState(copying);
  if (!begun && copying) setBegun(true);
  const said = copies && (arrived || begun) ? (move?.steps ?? []) : [];
  const steps = said.length ? said.map(({ step }) => step) : choice ? stepsOf(choice) : [];
  const ended = said.filter((each) => each.state === 'done').length;
  // One that failed at its very end failed at its last step.
  const done = arrived ? steps.length : error ? Math.min(ended, steps.length - 1) : ended;
  const beats = useBeats(done);
  // Why it stopped does not wait.
  const shown = error ? done : beats;
  const over = arrived && shown === steps.length;
  const runs = copies && !error && !arrived;
  useHold(
    runs ? 'goes-on' : (state?.at === 'check' || state?.at === 'asks') && 'asks',
    `The copy to ${name} goes on. Find it in Settings, Machines: Agents and your work.`,
  );
  const progress = runs ? move?.progress : undefined;
  const stateOf = (index: number): StepState => {
    if (!copies || index > shown) return 'todo';
    if (index < shown) return 'done';
    return error ? 'failed' : 'now';
  };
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
      title={over ? 'Everything arrived' : `Copying to ${name}`}
      line={over ? 'This Mac still has all of it.' : 'You can go on working on this Mac.'}
      foot={
        <div className="flex items-center justify-end gap-3">
          {progress && (
            <Muted size="xs" role="status" className="tabular-nums">
              {formatBytes(progress.done)} of {formatBytes(progress.all)}
            </Muted>
          )}
          {arrived ? (
            <Button disabled={!over} onClick={props.onNext}>
              Continue
            </Button>
          ) : (
            <Button variant="outline" onClick={runs ? props.onClose : props.onBack}>
              {runs ? 'Close, and let it go on' : 'Stop'}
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
        {steps.map((step, index) => {
          const now = stateOf(index);
          return (
            <StepLine key={step} state={now} {...stepText(step, choice)}>
              {now === 'failed' && why(error)}
            </StepLine>
          );
        })}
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
