import { Working } from '@/components/status/Working';
import { StepLine } from '@/components/steps/StepLine';
import { Button } from '@/components/ui/button';
import { RemoteCommand } from './RemoteCommand';
import type { GroupProps } from './SetupGroup';

/** What needs the person's own password there: one command to paste, then a look. */
export function ReadyGroup({ machine, steps, terminal, looking, onLook }: GroupProps) {
  const commands = steps.flatMap((step) => (step.state === 'todo' ? step.commands : []));
  return (
    <>
      {commands.length > 0 && (
        <RemoteCommand machine={machine} terminal={terminal} commands={commands} />
      )}
      <ul className="space-y-3">
        {steps.map((step) => (
          <StepLine
            key={step.id}
            state={step.state === 'done' ? 'done' : 'todo'}
            title={step.title}
            line={step.state === 'todo' && step.line}
          />
        ))}
      </ul>
      {looking ? (
        <Working>Checking the machine</Working>
      ) : (
        <Button size="sm" onClick={() => void onLook()}>
          {commands.length > 0 ? 'I ran it, check now' : 'Check again'}
        </Button>
      )}
    </>
  );
}
