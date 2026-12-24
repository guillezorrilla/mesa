import type { ReactNode } from 'react';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { stepsOf } from '../setup/groups';
import { LookAgain } from '../setup/LookAgain';
import type { useSetup } from '../setup/useSetup';
import { AgentRows } from '../signIn/AgentRows';
import { MoveBar } from './MoveBar';

/** The agents' sign-ins there come first, so that copied sessions can go on; each can be left out. */
export function SignInStep(
  props: ReturnType<typeof useSetup> & {
    name: string;
    onSetup: () => void;
    onNext: () => void;
    children?: ReactNode;
  },
) {
  const { name, setup, error, looking, look } = props;
  const steps = setup?.steps ?? [];
  const agents = stepsOf('agents', steps);
  const reached = steps[0]?.state === 'done';
  const missing = agents.filter(({ state }) => state !== 'done').length;
  return (
    <MachinePage
      title={`Move this Mac to ${name}`}
      line={`First sign in to your agents on ${name}, so your sessions can go on there.`}
      onBack={props.onSetup}
      foot={
        <div className="flex justify-end">
          <Button disabled={!reached} onClick={props.onNext}>
            {agents.length > 0 && missing === agents.length ? 'Skip for now' : 'Next'}
          </Button>
        </div>
      }
    >
      <MoveBar at={0} />
      {props.children}
      <LookAgain error={error} looking={looking} onLook={() => void look()} />
      {!setup && !error && <Working>Looking at what {name} has.</Working>}
      {setup && !reached && (
        <div className="space-y-2">
          <Muted>{name} has no Mesa that this one can work with yet. Setup has the steps.</Muted>
          <Button size="sm" variant="outline" onClick={props.onSetup}>
            Open setup
          </Button>
        </div>
      )}
      {reached && (
        <>
          <AgentRows machine={name} terminal={setup?.terminal ?? ''} steps={agents} onDone={look} />
          <Muted size="xs">
            Mesa installs an agent that is not there yet when you press Sign in. The sign-in is kept
            on {name} only. Leave out an agent you do not use: its sessions are copied and wait.
          </Muted>
        </>
      )}
    </MachinePage>
  );
}
