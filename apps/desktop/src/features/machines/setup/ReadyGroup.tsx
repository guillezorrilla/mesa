import { Working } from '@/components/status/Working';
import { StepLine } from '@/components/steps/StepLine';
import { Button } from '@/components/ui/button';
import { Command } from '../guide/GuideSteps';
import type { GroupProps } from './SetupGroup';

/** `commands` run on the machine, as one line for a terminal on this Mac. */
export const remoteLine = (terminal: string, commands: readonly string[]) =>
  `${terminal} '${commands.join(' && ').replaceAll("'", "'\\''")}'`;

/** What needs the person's own password there: one command to paste, then a look. */
export function ReadyGroup({ steps, terminal, looking, onLook }: GroupProps) {
  const commands = steps.flatMap((step) => (step.state === 'todo' ? step.commands : []));
  return (
    <>
      {commands.length > 0 && <Command value={remoteLine(terminal, commands)} />}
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
