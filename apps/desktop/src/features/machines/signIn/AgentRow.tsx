import type { SetupStep } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { RemoteCommand } from './RemoteCommand';
import { SignInAsks } from './SignInAsks';
import { BUSY, reasonOf } from './signInWords';
import { useSignIn } from './useSignIn';

/** One agent's sign-in on a machine, made here: the agent runs there, and the browser is this Mac's. */
export function AgentRow(props: {
  machine: string;
  /** What opens a terminal on the machine. */
  terminal: string;
  step: SetupStep;
  /** Reads the machine again, and ends once it did. */
  onDone: () => Promise<unknown>;
}) {
  const { machine, step } = props;
  const { state, start, give } = useSignIn(
    (machines) => machines.signIn(machine, step.id),
    props.onDone,
  );
  const done = step.state === 'done';
  const resting = state.at === 'idle' || state.at === 'failed';
  const busy = BUSY[state.at];
  return (
    <li className="space-y-2 px-4 py-3">
      <div className="flex min-h-8 items-center justify-between gap-3">
        <p className="text-sm">{step.title}</p>
        {done && (
          <p className="flex items-center gap-1.5 text-sm text-state-idle">
            <CircleCheck aria-hidden className="size-4" /> Signed in
          </p>
        )}
        {!done && resting && (
          <Button
            size="sm"
            variant="outline"
            aria-label={`Sign in to ${step.title}`}
            onClick={start}
          >
            {state.at === 'failed' ? 'Try again' : 'Sign in'}
          </Button>
        )}
      </div>
      {!done && <SignInAsks state={state} onGive={give} />}
      {!done && state.at === 'failed' && (
        <>
          <ErrorLine>{reasonOf(state.reason)}</ErrorLine>
          {step.commands.length > 0 && (
            <>
              <Muted>Try again, or run this in Terminal on this Mac:</Muted>
              <RemoteCommand
                machine={props.machine}
                terminal={props.terminal}
                commands={step.commands}
              />
            </>
          )}
        </>
      )}
      {!done && busy && <Working>{busy}</Working>}
    </li>
  );
}
