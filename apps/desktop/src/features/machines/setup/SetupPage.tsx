import type { SetupStepId } from '@mesa/core';
import { useState } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { RulesNote } from '../RulesNote';
import { SetupStepRow } from './SetupStepRow';
import { useSetup } from './useSetup';

/** What a machine still needs, step by step: each is done when the machine shows it is. */
export function SetupPage(props: {
  name: string;
  /** Shows the machine; none while the window shows it already. */
  onOpen: (() => void) | undefined;
  onClose: () => void;
}) {
  const { name, onOpen, onClose } = props;
  const { known, changed } = usePlace();
  const { setup, error, looking, look } = useSetup(name);
  /** The step a person opened; none is the next one to do. */
  const [picked, setPicked] = useState<SetupStepId>();
  const steps = setup?.steps ?? [];
  const todo = steps.filter((step) => step.state === 'todo');
  const shown = (todo.find((step) => step.id === picked) ?? todo[0])?.id;
  const left = setup?.left ?? 0;
  const line = !setup
    ? `Looking at what ${name} has.`
    : left
      ? `${left} of ${steps.length} steps left. You can close this and come back from Settings, Machines.`
      : 'All steps are done or skipped.';
  return (
    <MachinePage
      title={`Set up ${name}`}
      line={error && !setup ? `${name} is in your list. It does not answer yet.` : line}
      foot={
        <div className="flex items-center justify-end gap-2">
          {looking && setup && (
            <Muted role="status" className="mr-auto">
              Looking at the machine
            </Muted>
          )}
          <Button variant={onOpen ? 'outline' : 'default'} onClick={onClose}>
            {onOpen && left ? 'Later' : 'Close'}
          </Button>
          {onOpen && (
            <Button disabled={steps[0]?.state !== 'done'} onClick={onOpen}>
              Open {name}
            </Button>
          )}
        </div>
      }
    >
      <RulesNote company={known?.company} />
      {error && (
        <div className="space-y-2">
          <ErrorLine>{error}</ErrorLine>
          <Button size="sm" variant="outline" disabled={looking} onClick={() => void look()}>
            {looking ? 'Checking' : 'Check again'}
          </Button>
        </div>
      )}
      {!setup && !error && <Muted role="status">This can take half a minute.</Muted>}
      {todo.some((step) => step.commands.length > 0) && (
        <div className="space-y-1.5">
          <p className="text-sm">Run the commands on the machine. This opens a terminal there:</p>
          <CopyField value={setup?.terminal ?? ''} />
        </div>
      )}
      <ol className="space-y-4">
        {steps.map((step, index) => (
          <SetupStepRow
            key={step.id}
            n={index + 1}
            machine={name}
            step={step}
            open={step.id === shown}
            looking={looking}
            onShow={() => setPicked(step.id)}
            onLook={(change) => {
              setPicked(change?.unskip);
              if (!change) changed(name);
              return look(change);
            }}
          />
        ))}
      </ol>
    </MachinePage>
  );
}
