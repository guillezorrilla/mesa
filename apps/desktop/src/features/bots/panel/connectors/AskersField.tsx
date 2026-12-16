import type { BotPlace } from '@mesa/core';
import { Plus, X } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { askerWords, withAskers, wordsOf } from './placeWords';

const CHIP = 'inline-flex h-7 items-center rounded-full border text-xs';

/**
 * Who can ask in `place`: the person, always, then one chip per login with its remove button, and
 * Add. `all` is the bot's askers everywhere; `onChange` resolves false when they were refused.
 */
export function AskersField(props: {
  place: BotPlace;
  all: readonly string[];
  disabled: boolean;
  onChange: (askers: string) => Promise<boolean>;
}) {
  const { place, all, disabled, onChange } = props;
  const [typed, setTyped] = useState<string>();
  const { login } = wordsOf(place.place);
  return (
    <ul aria-label={`Who can ask on ${place.name}`} className="flex flex-wrap items-center gap-1.5">
      <li className={`${CHIP} px-2.5`}>You</li>
      {place.askers.map((asker) => {
        const words = askerWords(asker, place.place);
        return (
          <li key={asker} className={`${CHIP} max-w-full gap-1 pr-1 pl-2.5`}>
            <span className="truncate" title={asker}>
              {words}
            </span>
            <button
              type="button"
              aria-label={`Remove ${words}`}
              disabled={disabled}
              className="rounded-full p-1 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
              onClick={() => void onChange(all.filter((each) => each !== asker).join(','))}
            >
              <X aria-hidden className="size-3" />
            </button>
          </li>
        );
      })}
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
            <Plus aria-hidden /> Add a person
          </Button>
        ) : (
          <form
            className="flex items-center gap-1.5"
            onSubmit={(event) => {
              event.preventDefault();
              if (!typed.trim()) return setTyped(undefined);
              void onChange(withAskers(all, typed, place.place)).then(
                (added) => added && setTyped(undefined),
              );
            }}
          >
            <Input
              autoFocus
              aria-label={`Their ${place.name} ${login}`}
              placeholder={`Their ${login}`}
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
  );
}
