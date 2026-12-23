import { Loader2 } from 'lucide-react';
import { type FormEvent, useId, useRef } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Command } from '../guide/GuideSteps';
import { useSignIn } from './useSignIn';

const REASONS: Record<string, string> = {
  install: 'It could not be installed.',
  'no-page': 'It gave no sign-in page that Mesa knows.',
  refused: 'It did not sign in.',
  'timed-out': 'The sign-in took too long.',
  unseen: 'The machine does not show it as signed in yet.',
  lost: 'The connection ended before the sign-in did.',
};

const BUSY = { starting: 'Starting', installing: 'Installing it first', checking: 'Signing in' };

/** One agent's sign-in on a machine, made here: the agent runs there, and the browser is this Mac's. */
export function AgentSignIn(props: {
  machine: string;
  agent: string;
  name: string;
  /** What signs in from a terminal there, shown when this does not work. */
  commands: readonly string[];
  /** Reads the machine again, and ends once it did. */
  onDone: () => Promise<void>;
}) {
  const { state, start, give } = useSignIn(props.machine, props.agent, props.onDone);
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  const paste = (event: FormEvent) => {
    event.preventDefault();
    const input = field.current;
    const code = input?.value.trim();
    if (!input || !code) return;
    // Out of the page at once.
    input.value = '';
    give(code);
  };
  if (state.at === 'page')
    return state.code ? (
      <p role="status" className="text-sm">
        Your browser opened the sign-in page. Type this code there:{' '}
        <span className="select-text font-mono">{state.code}</span>
      </p>
    ) : (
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
        {state.again && (
          <ErrorLine>That code was not taken. Copy all of it and paste it again.</ErrorLine>
        )}
      </form>
    );
  if (state.at !== 'idle' && state.at !== 'failed')
    return (
      <p role="status" className="flex items-center gap-1.5 text-muted-foreground text-sm">
        <Loader2 aria-hidden className="size-4 animate-spin motion-reduce:animate-none" />
        {BUSY[state.at]}
      </p>
    );
  return (
    <div className="space-y-2">
      {state.at === 'failed' && (
        <>
          <ErrorLine>{REASONS[state.reason ?? ''] ?? REASONS.refused}</ErrorLine>
          <Muted>Try again, or run this in a terminal on the machine:</Muted>
          {props.commands.map((command) => (
            <Command key={command} value={command} />
          ))}
        </>
      )}
      <Button size="sm" variant="outline" aria-label={`Sign in to ${props.name}`} onClick={start}>
        {state.at === 'failed' ? 'Try again' : 'Sign in'}
      </Button>
    </div>
  );
}
