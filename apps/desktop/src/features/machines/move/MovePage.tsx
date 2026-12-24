import type { MachineMove } from '@mesa/core';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { MachinePage } from '../dialog/MachinePage';
import { LookAgain } from '../setup/LookAgain';
import { useSetup } from '../setup/useSetup';
import { CheckStep } from './CheckStep';
import { ChooseStep } from './ChooseStep';
import { CopyStep } from './CopyStep';
import { DoneStep } from './done/DoneStep';
import { SignInStep } from './SignInStep';
import { useMachineMove } from './useMachineMove';

const chosen = ({ projects, without, take }: MachineMove): MachineMoveChoice => ({
  projects,
  without,
  take,
});

/** Copies what this Mac has to a machine: sign in there, choose, check, copy, and say which one is in use. */
export function MovePage(props: {
  name: string;
  /** Shows the machine; none while the window shows it already. */
  onOpen: (() => void) | undefined;
  onSetup: () => void;
  onClose: () => void;
}) {
  const { name, onSetup, onClose } = props;
  const setup = useSetup(name);
  const { move, loaded, unread, busy, copy, look, ...state } = useMachineMove(name);
  const [step, setStep] = useState<'sign-in' | 'choose' | 'check'>();
  const [choice, setChoice] = useState<MachineMoveChoice>();
  if (!loaded)
    return (
      <MachinePage title={`Move this Mac to ${name}`} line="Looking at what was copied before.">
        <LookAgain error={unread} looking={false} onLook={() => void look()} />
        {!unread && <Working>One moment.</Working>}
      </MachinePage>
    );
  if (busy)
    return (
      <CopyStep
        name={name}
        choice={choice ?? (move && chosen(move))}
        move={move}
        onClose={onClose}
      />
    );
  if (move && !step)
    return (
      <DoneStep
        name={name}
        move={move}
        error={state.error}
        setup={setup.setup}
        onGoOn={() => void copy(choice ?? chosen(move))}
        onMore={() => {
          setChoice(chosen(move));
          setStep('choose');
        }}
        onChanged={async () => void (await look())}
        onOpen={props.onOpen}
        onSetup={onSetup}
        onClose={onClose}
      />
    );
  if (step === 'check' && choice)
    return (
      <CheckStep
        name={name}
        choice={choice}
        error={state.error}
        onBack={() => setStep('choose')}
        onCopy={(take) => {
          const whole = { ...choice, take };
          setChoice(whole);
          void copy(whole).then((begun) => begun && setStep(undefined));
        }}
      />
    );
  if (step === 'choose')
    return (
      <ChooseStep
        name={name}
        choice={choice}
        onBack={() => setStep(move ? undefined : 'sign-in')}
        onNext={(next) => {
          setChoice(next);
          setStep('check');
        }}
      />
    );
  return (
    <SignInStep name={name} {...setup} onSetup={onSetup} onNext={() => setStep('choose')}>
      <ErrorLine>{state.error}</ErrorLine>
    </SignInStep>
  );
}
