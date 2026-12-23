import { Plus, X } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { PersonName } from './PersonName';

const CHIP = 'inline-flex h-7 items-center rounded-full border text-xs';

/** Someone who can ask: what their chip reads, and the id beside a name. */
export type Person = { key: string; name: string; id?: string };

/**
 * Who can ask in one place: the person, always, then a chip for each of `people` with its remove
 * button, and Add. `onAdd` and `onRemove` resolve false when they were refused.
 */
export function PeopleField(props: {
  /** Where, as in "Who can ask on GitHub". */
  label: string;
  people: readonly Person[];
  disabled: boolean;
  add: string;
  /** What the field takes, as its placeholder and its name. */
  field: { placeholder: string; label: string };
  onAdd: (typed: string) => Promise<boolean>;
  onRemove: (key: string) => Promise<boolean>;
  /** Under them, what else there is to say. */
  children?: ReactNode;
}) {
  const { people, disabled, field } = props;
  const [typed, setTyped] = useState<string>();
  return (
    <div className="space-y-1.5">
      <Muted size="xs">Who can ask. Asks run on this Mac with your access.</Muted>
      <ul aria-label={props.label} className="flex flex-wrap items-center gap-1.5">
        <li className={`${CHIP} px-2.5`}>You</li>
        {people.map(({ key, name, id }) => (
          <li key={key} className={`${CHIP} max-w-full gap-1 pr-1 pl-2.5`}>
            <span className="truncate" title={key}>
              <PersonName name={name} id={id} />
            </span>
            <button
              type="button"
              aria-label={`Remove ${name}`}
              disabled={disabled}
              className="rounded-full p-1 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
              onClick={() => void props.onRemove(key)}
            >
              <X aria-hidden className="size-3" />
            </button>
          </li>
        ))}
        <li>
          {typed === undefined ? (
            <Button
              type="button"
              variant="outline"
              size="xs"
              disabled={disabled}
              className="h-7 rounded-full border-dashed px-2.5 font-normal text-muted-foreground shadow-none"
              onClick={() => setTyped('')}
            >
              <Plus aria-hidden /> {props.add}
            </Button>
          ) : (
            <form
              className="flex items-center gap-1.5"
              onSubmit={(event) => {
                event.preventDefault();
                if (!typed.trim()) return setTyped(undefined);
                void props.onAdd(typed).then((added) => added && setTyped(undefined));
              }}
            >
              <Input
                autoFocus
                aria-label={field.label}
                placeholder={field.placeholder}
                className="h-7 w-44 rounded-full px-2.5 text-xs md:text-xs"
                value={typed}
                onChange={({ target }) => setTyped(target.value)}
                onKeyDown={(event) => {
                  if (event.key !== 'Escape') return;
                  // The pane's own Escape leaves it.
                  event.preventDefault();
                  setTyped(undefined);
                }}
              />
              <Button type="submit" size="xs" disabled={disabled || !typed.trim()}>
                Add
              </Button>
            </form>
          )}
        </li>
      </ul>
      {props.children}
    </div>
  );
}
