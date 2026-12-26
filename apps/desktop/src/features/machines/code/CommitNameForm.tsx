import type { CommitName } from '@mesa/core';
import { useActionState, useId } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

/** The name and email git on a machine has none of, offered as this Mac has them and set on a press. */
export function CommitNameForm(props: {
  machine: string;
  there: CommitName;
  here: CommitName;
  /** Sets them, and says why when it could not. */
  onSet: (name: string, email: string) => Promise<string | undefined>;
}) {
  const { machine, there, here, onSet } = props;
  const id = useId();
  const [error, set, setting] = useActionState(
    (_: string | undefined, form: FormData) =>
      onSet(String(form.get('name')), String(form.get('email'))),
    undefined,
  );
  const field = (name: 'name' | 'email', label: string) => (
    <div className="space-y-1">
      <Label htmlFor={`${id}-${name}`}>{label}</Label>
      <Input
        id={`${id}-${name}`}
        name={name}
        type={name === 'email' ? 'email' : 'text'}
        defaultValue={there[name] ?? here[name] ?? ''}
        autoComplete="off"
        spellCheck={false}
        required
      />
    </div>
  );
  return (
    <form action={set} aria-label="Your name on commits" className="space-y-3">
      <div>
        <h3 className="font-medium text-sm">Your name on commits</h3>
        <Muted size="xs">
          Git on {machine} has none yet. A project with a name of its own keeps it.
        </Muted>
      </div>
      <div className="grid gap-3 sm:grid-cols-2">
        {field('name', 'Name')}
        {field('email', 'Email')}
      </div>
      <ErrorLine>{error}</ErrorLine>
      <Button type="submit" size="sm" variant="outline" disabled={setting}>
        {setting ? 'Setting it' : 'Use these'}
      </Button>
    </form>
  );
}
