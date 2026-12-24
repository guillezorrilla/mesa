import type { SetupStepId } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { StepLine } from '@/components/steps/StepLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { GroupProps } from './SetupGroup';
import { SkipButton } from './SkipButton';
import { useNotesSetup } from './useNotesSetup';
import type { Look } from './useSetup';

/** Said before the machine has a vault, when it gives no line of its own. */
const LINES: Partial<Record<SetupStepId, string>> = {
  restart: 'If the machine restarts, your sessions open again and automations go on.',
  copy: 'To read its notes here, also while the machine is off.',
};
const NOW: Partial<Record<SetupStepId, string>> = {
  vault: 'Making the vault',
  restart: 'Turning it on',
  copy: 'Copying the notes to this Mac',
};

/** The vault, picked by the person; the services and the Mac's copy follow from one press. */
export function NotesGroup({ machine, steps, looking, onLook }: GroupProps) {
  const { acting, error, start, stateOf, clear } = useNotesSetup(machine, onLook);
  const [vault, setVault] = useState<'new' | 'send'>('new');
  const picks = steps.some((step) => step.id === 'vault' && step.state !== 'done');
  const left = steps.some((step) => step.state === 'todo' || step.state === 'waits');
  const busy = acting || looking;
  const send = picks && vault === 'send';
  const skip: Look = (change) => {
    clear();
    return onLook(change);
  };
  return (
    <>
      {picks && !acting && (
        <ChoiceCards
          label="Its notes"
          value={vault}
          onChange={setVault}
          choices={[
            ['new', 'Start with an empty vault', 'Its sessions write their own notes there.'],
            ['send', "Copy this Mac's vault", 'Its sessions start with what yours know.'],
          ]}
        />
      )}
      {send && !acting && (
        <Muted>
          Every note of your vault is copied to {machine}. Whoever can read the machine's disk can
          read them. Your own vault is not changed, and stays where it is.
        </Muted>
      )}
      <ul className="space-y-3">
        {steps.map((step) => {
          const state = stateOf(step);
          return (
            <StepLine
              key={step.id}
              state={state}
              title={step.title}
              line={
                state === 'now'
                  ? NOW[step.id]
                  : state !== 'done' && step.id !== 'vault' && (step.line || LINES[step.id])
              }
              action={!busy && <SkipButton step={step} disabled={busy} onLook={skip} />}
            />
          );
        })}
      </ul>
      <ErrorLine>{error}</ErrorLine>
      {busy ? (
        <Working>
          {acting && !looking
            ? 'Setting it up. A big vault takes a few minutes.'
            : 'Checking the machine'}
        </Working>
      ) : (
        left && (
          <Button size="sm" onClick={() => start(steps, vault)}>
            {error ? 'Try again' : send ? 'Copy my vault and set up' : 'Set up'}
          </Button>
        )
      )}
    </>
  );
}
