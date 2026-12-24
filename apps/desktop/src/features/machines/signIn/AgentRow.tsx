import type { SetupStep } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { type FormEvent, useId, useRef } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { RemoteCommand } from './RemoteCommand';
import { type SignInState, useSignIn } from './useSignIn';

const REASONS: Record<string, string> = {
  install: 'It could not be installed.',
  'no-page': 'It gave no sign-in page that Mesa knows.',
  refused: 'It did not sign in.',
  'timed-out': 'The sign-in took too long.',
  unseen: 'The machine does not show it as signed in yet.',
  lost: 'The connection ended before the sign-in did.',
};

const BUSY: Partial<Record<SignInState['at'], string>> = {
  starting: 'Starting',
  installing: 'Installing it first. This takes a minute or two.',
  checking: 'Signing in',
};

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
  const { state, start, give } = useSignIn(machine, step.id, props.onDone);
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
      {!done && state.at === 'page' && <SignInPage page={state} onCode={give} />}
      {!done && state.at === 'failed' && (
        <>
          <ErrorLine>{REASONS[state.reason ?? ''] ?? REASONS.refused}</ErrorLine>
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

/** While the browser has the agent's page: the code to type there, or the field for the one it gives. */
function SignInPage(props: {
  page: Extract<SignInState, { at: 'page' }>;
  onCode: (code: string) => void;
}) {
  const { page } = props;
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  const paste = (event: FormEvent) => {
    event.preventDefault();
    const input = field.current;
    const code = input?.value.trim();
    if (!input || !code) return;
    // Out of the page at once.
    input.value = '';
    props.onCode(code);
  };
  const again = <ExternalLink href={page.url}>Open the page again</ExternalLink>;
  if (page.code)
    return (
      <p role="status" className="text-sm">
        Your browser opened the sign-in page. Type this code there:{' '}
        <span className="select-text font-mono">{page.code}</span>. {again}
      </p>
    );
  return (
    <form className="space-y-1.5" onSubmit={paste}>
      <Label htmlFor={id} className="font-normal leading-normal">
        Your browser opened the sign-in page. Paste the code it gives you.
      </Label>
      <div className="flex gap-2">
        <Input
          ref={field}
          id={id}
          type="password"
          autoFocus
          autoComplete="off"
          spellCheck={false}
          required
        />
        <Button type="submit">Continue</Button>
      </div>
      {page.again && (
        <ErrorLine>That code was not taken. Copy all of it and paste it again.</ErrorLine>
      )}
      <p className="text-xs">{again}</p>
    </form>
  );
}
