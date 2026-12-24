import { type FormEvent, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { StepLine } from '@/components/steps/StepLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Command } from '../guide/GuideSteps';
import { remoteLine } from './ReadyGroup';
import type { GroupProps } from './SetupGroup';
import { SkipButton } from './SkipButton';
import { useStep } from './useStep';

/** The first project and the phone. */
export function StartGroup({ machine, steps, terminal, looking, onLook, onMove }: GroupProps) {
  return (
    <ul className="space-y-5">
      {steps.map((step) => (
        <StepLine
          key={step.id}
          state={step.state === 'done' ? 'done' : 'todo'}
          title={step.title}
          line={step.state === 'todo' && step.line}
          action={
            step.id === 'phone' && step.state !== 'skipped' ? (
              step.state !== 'done' && <Muted size="xs">Optional</Muted>
            ) : (
              <SkipButton step={step} disabled={looking} onLook={onLook} />
            )
          }
        >
          {step.state === 'todo' && step.id === 'project' && (
            <>
              <Button size="sm" variant="outline" onClick={onMove}>
                Bring projects from this Mac
              </Button>
              <AddProject machine={machine} onDone={onLook} />
            </>
          )}
          {step.state === 'todo' && step.id === 'phone' && (
            <>
              <Command value={remoteLine(terminal, step.commands)} />
              <Button
                size="sm"
                variant="outline"
                disabled={looking}
                aria-label={`Check ${step.title}`}
                onClick={() => void onLook()}
              >
                {looking ? 'Checking' : 'I scanned it, check now'}
              </Button>
            </>
          )}
        </StepLine>
      ))}
    </ul>
  );
}

/** A project by its git address, cloned there with the machine's own access. */
function AddProject({ machine, onDone }: { machine: string; onDone: () => Promise<unknown> }) {
  const { acting, error, run } = useStep(onDone);
  const [url, setUrl] = useState('');
  const clone = (event: FormEvent) => {
    event.preventDefault();
    if (url.trim()) run((mac) => mac.call('machines.clone', { name: machine, url: url.trim() }));
  };
  return (
    <form className="space-y-1.5" onSubmit={clone}>
      <Label htmlFor="setup-project">Git address</Label>
      <div className="flex gap-2">
        <Input
          id="setup-project"
          value={url}
          placeholder="https://github.com/lantern/cove.git"
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => setUrl(event.target.value)}
        />
        <Button type="submit" disabled={acting || !url.trim()}>
          Clone it
        </Button>
      </div>
      {acting && <Working>Cloning. A big project takes a few minutes.</Working>}
      <ErrorLine>{error}</ErrorLine>
    </form>
  );
}
