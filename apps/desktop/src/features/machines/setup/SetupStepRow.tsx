import type { SetupStep, SetupStepId } from '@mesa/core';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Command } from '../guide/GuideSteps';
import { AgentSignIn } from '../signIn/AgentSignIn';
import { AddProject, MakeCopy, OpenAgain } from './StepActions';
import { VaultStep } from './VaultStep';

const DONE: Record<SetupStepId, string> = {
  mesa: 'Installed',
  tools: 'Found',
  stay: 'On',
  vault: 'Ready',
  restart: 'On',
  claude: 'Signed in',
  antigravity: 'Signed in',
  codex: 'Signed in',
  project: 'Added',
  copy: 'Copied',
  phone: 'Paired',
};

export type Look = (change?: { skip?: SetupStepId; unskip?: SetupStepId }) => Promise<void>;

/** One step of a setup: its state, and what does it while it is the open one. */
export function SetupStepRow(props: {
  n: number;
  machine: string;
  step: SetupStep;
  open: boolean;
  looking: boolean;
  onShow: () => void;
  /** Reads the machine again, once a step may be done. */
  onLook: Look;
}) {
  const { machine, step, open, looking, onLook } = props;
  const { id, title, state } = step;
  const small = { size: 'xs', variant: 'ghost', disabled: looking } as const;
  return (
    <NumberedStep
      n={props.n}
      title={title}
      done={state === 'done'}
      {...(open && { line: step.line })}
      action={
        <span className="flex items-center gap-1">
          {state === 'done' && <Muted size="xs">{DONE[id]}</Muted>}
          {state === 'waits' && <Muted size="xs">Later</Muted>}
          {state === 'skipped' && (
            <>
              <Muted size="xs">Skipped</Muted>
              <Button
                {...small}
                aria-label={`Do ${title}`}
                onClick={() => void onLook({ unskip: id })}
              >
                Do it
              </Button>
            </>
          )}
          {state === 'todo' && !open && (
            <Button
              size="xs"
              variant="ghost"
              aria-expanded={false}
              aria-label={`Show ${title}`}
              onClick={props.onShow}
            >
              Show
            </Button>
          )}
          {open && step.canSkip && (
            <Button
              {...small}
              aria-label={`Skip ${title}`}
              onClick={() => void onLook({ skip: id })}
            >
              Skip
            </Button>
          )}
        </span>
      }
    >
      {open && <StepBody machine={machine} step={step} looking={looking} onLook={onLook} />}
    </NumberedStep>
  );
}

function StepBody(props: { machine: string; step: SetupStep; looking: boolean; onLook: Look }) {
  const { machine, step, looking, onLook } = props;
  const done = () => onLook();
  switch (step.id) {
    case 'vault':
      return <VaultStep machine={machine} onDone={done} />;
    case 'restart':
      return <OpenAgain machine={machine} onDone={done} />;
    case 'project':
      return <AddProject machine={machine} onDone={done} />;
    case 'copy':
      return <MakeCopy machine={machine} onDone={done} />;
    case 'claude':
    case 'antigravity':
    case 'codex':
      return (
        <AgentSignIn
          key={step.id}
          machine={machine}
          agent={step.id}
          name={step.title}
          commands={step.commands}
          onDone={done}
        />
      );
    default:
      return (
        <>
          {step.commands.map((command) => (
            <Command key={command} value={command} />
          ))}
          <Button
            size="sm"
            variant="outline"
            className="w-fit"
            disabled={looking}
            aria-label={`Check ${step.title}`}
            onClick={() => void done()}
          >
            {looking ? 'Checking' : 'Check'}
          </Button>
        </>
      );
  }
}
