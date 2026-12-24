import { useEffect, useRef } from 'react';
import { Button } from '@/components/ui/button';
import type { StartStep } from '@/lib/calls/runSteps';
import { cn } from '@/lib/utils';
import { StepMark } from './StepMark';

/**
 * Each step of a start as it runs, then the session it opened, shown on its own (Open session
 * stays as a way back); Back when a step failed.
 */
export function StartProgress(props: {
  /** What is starting: "Starting LC-2", "Starting the review of #482". */
  title: string;
  steps: StartStep[];
  session?: string;
  onBack: () => void;
  onSession: (id: string) => void;
}) {
  const failed = props.steps.some((step) => step.state === 'failed');
  const done = props.steps.every((step) => step.state === 'done');
  const { session, onSession } = props;
  // Once: a re-render after the switch must not switch again.
  const shown = useRef<string>(undefined);
  useEffect(() => {
    if (!session || !done || shown.current === session) return;
    shown.current = session;
    onSession(session);
  }, [session, done, onSession]);
  return (
    <div className="grid gap-4 border-t bg-card px-6 py-5" data-testid="start-progress">
      <h3 className="text-[15px] font-semibold">{props.title}</h3>
      <ol className="grid gap-2.5">
        {props.steps.map((step) => (
          <li
            key={step.label}
            className={cn(
              'flex items-center gap-2.5 text-sm',
              step.state === 'todo' && 'text-muted-foreground',
            )}
          >
            <StepMark state={step.state} />
            {step.label}
          </li>
        ))}
      </ol>
      <div className="flex justify-end gap-2">
        {failed && (
          <Button variant="outline" onClick={props.onBack}>
            Back
          </Button>
        )}
        {session && <Button onClick={() => onSession(session)}>Open session</Button>}
      </div>
    </div>
  );
}
