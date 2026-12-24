import { type FormEvent, type ReactNode, useId, useRef, useState } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { SignInState } from './useSignIn';

/** What a sign-in waits for the person to do: a code to type in the browser, one to paste here, a choice. */
export function SignInAsks({
  state,
  onGive,
}: {
  state: SignInState;
  onGive: (text: string) => void;
}) {
  /** Asked for again with a token that was not taken, so it stays in its field. */
  const [email, setEmail] = useState('');
  if (state.at === 'choose')
    return (
      <fieldset className="space-y-2">
        <legend className="pb-2 text-sm">Which one do you want to use there?</legend>
        <div className="flex flex-wrap gap-2">
          {state.names.map((name) => (
            <Button key={name} size="sm" variant="outline" onClick={() => onGive(name)}>
              {name}
            </Button>
          ))}
        </div>
      </fieldset>
    );
  if (state.at !== 'page' && state.at !== 'token') return null;
  const again = <ExternalLink href={state.url}>Open the page again</ExternalLink>;
  if (state.at === 'token')
    return (
      <Paste
        key="token"
        label="Your browser opened the page that makes a token. Give it these permissions, then paste it here once."
        wrong={
          state.again &&
          (state.lacks
            ? `That token does not have ${state.lacks}. Make another with all of these.`
            : 'That email and token were not accepted. Look at both, or make another token.')
        }
        onGive={(token) => onGive(`${email.trim()} ${token}`)}
        again={again}
      >
        <ul aria-label="Permissions" className="space-y-0.5 text-xs">
          {state.scopes.map((scope, index) => (
            <li key={scope} className="select-text">
              <span className="font-mono">{scope}</span>{' '}
              <span className="text-muted-foreground">{state.uses[index]}</span>
            </li>
          ))}
        </ul>
        <Input
          type="email"
          aria-label="Your Atlassian email"
          placeholder="Your Atlassian email"
          value={email}
          onChange={(event) => setEmail(event.target.value)}
          autoComplete="off"
          spellCheck={false}
          required
        />
      </Paste>
    );
  if (state.code)
    return (
      <div role="status" className="space-y-1.5 text-sm">
        <p>Your browser opened the sign-in page. Type this code there:</p>
        <div className="max-w-60">
          <CopyField value={state.code} />
        </div>
        <Muted size="xs">{again}</Muted>
      </div>
    );
  return (
    <Paste
      label="Your browser opened the sign-in page. Paste the code it gives you."
      wrong={state.again && 'That code was not taken. Copy all of it and paste it again.'}
      onGive={onGive}
      again={again}
    />
  );
}

function Paste(props: {
  label: string;
  wrong: string | false;
  again: ReactNode;
  onGive: (text: string) => void;
  children?: ReactNode;
}) {
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  const paste = (event: FormEvent) => {
    event.preventDefault();
    const input = field.current;
    const text = input?.value.trim();
    if (!input || !text) return;
    // Out of the page at once.
    input.value = '';
    props.onGive(text);
  };
  return (
    <form className="space-y-2" onSubmit={paste}>
      <Label htmlFor={id} className="font-normal leading-normal">
        {props.label}
      </Label>
      {props.children}
      <div className="flex gap-2">
        <Input
          ref={field}
          id={id}
          type="password"
          autoFocus={!props.children}
          placeholder={props.children ? 'The token' : undefined}
          autoComplete="off"
          spellCheck={false}
          required
        />
        <Button type="submit">Continue</Button>
      </div>
      {props.wrong && <ErrorLine>{props.wrong}</ErrorLine>}
      <p className="text-xs">{props.again}</p>
    </form>
  );
}
