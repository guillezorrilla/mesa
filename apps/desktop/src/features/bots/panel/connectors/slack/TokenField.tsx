import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';

const PREFIX = { app: 'xapp-', bot: 'xoxb-' } as const;
export type TokenName = keyof typeof PREFIX;

const good = (name: TokenName, token: string) =>
  token.startsWith(PREFIX[name]) && /^\S{6,}$/.test(token);

/** One of the app's two tokens, only ever in its input: the form reads it, and empties it as it is sent. */
export function TokenField(props: {
  name: TokenName;
  disabled: boolean;
  /** Says whether what is in it can be a token of its kind. */
  onGood: (good: boolean) => void;
}) {
  const { name } = props;
  const label = `${name} token`;
  const [wrong, setWrong] = useState(false);
  return (
    <div className="grid w-full gap-1.5">
      <Input
        name={name}
        type="password"
        aria-label={label}
        aria-invalid={wrong}
        placeholder={`Paste it here: ${PREFIX[name]}...`}
        autoComplete="off"
        spellCheck={false}
        disabled={props.disabled}
        onChange={({ target }) => {
          const token = target.value.trim();
          setWrong(token.length >= PREFIX[name].length && !token.startsWith(PREFIX[name]));
          props.onGood(good(name, token));
        }}
      />
      {wrong && (
        <ErrorLine className="text-xs">
          That is not the {label}: it starts with {PREFIX[name]}
        </ErrorLine>
      )}
    </div>
  );
}
