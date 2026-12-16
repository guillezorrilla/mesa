import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/**
 * One of the app's two tokens, only ever in its input: the form reads and empties it. A pasted one
 * goes on by itself; a typed one on Next or Enter.
 */
export function TokenField(props: {
  name: 'app' | 'bot';
  label: string;
  prefix: 'xapp-' | 'xoxb-';
  disabled: boolean;
  onGiven: (token: string) => void;
}) {
  const [problem, setProblem] = useState<string>();
  const [good, setGood] = useState(false);
  const given = (token: string) => token.startsWith(props.prefix) && /^\S{6,}$/.test(token);
  const go = (form: HTMLFormElement | null) => {
    const input = form?.elements.namedItem(props.name);
    const token = input instanceof HTMLInputElement ? input.value.trim() : '';
    if (given(token)) props.onGiven(token);
  };
  return (
    <div className="grid gap-1.5">
      <div className="flex gap-2">
        <Input
          name={props.name}
          type="password"
          aria-label={props.label}
          aria-invalid={problem !== undefined}
          placeholder={`Paste it here: ${props.prefix}...`}
          autoComplete="off"
          spellCheck={false}
          disabled={props.disabled}
          onChange={({ target, nativeEvent }) => {
            const token = target.value.trim();
            const pasted = (nativeEvent as InputEvent).inputType === 'insertFromPaste';
            setGood(given(token));
            setProblem(
              pasted && !given(token)
                ? `That is not the ${props.label}: it starts with ${props.prefix}`
                : undefined,
            );
            if (pasted && given(token)) props.onGiven(token);
          }}
          onKeyDown={(event) => {
            if (event.key !== 'Enter') return;
            event.preventDefault();
            go(event.currentTarget.form);
          }}
        />
        <Button
          type="button"
          variant="outline"
          disabled={props.disabled || !good}
          onClick={(event) => go(event.currentTarget.form)}
        >
          Next
        </Button>
      </div>
      {problem && (
        <p role="alert" className="text-destructive text-xs">
          {problem}
        </p>
      )}
    </div>
  );
}
