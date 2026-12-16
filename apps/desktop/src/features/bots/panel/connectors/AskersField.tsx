import type { BotPlace } from '@mesa/core';
import { PeopleField } from './PeopleField';
import { askerWords, withAskers, wordsOf } from './placeWords';

/**
 * Who can ask in `place`. `all` is the bot's askers everywhere; `onChange` resolves false when they
 * were refused.
 */
export function AskersField(props: {
  place: BotPlace;
  all: readonly string[];
  disabled: boolean;
  onChange: (askers: string) => Promise<boolean>;
}) {
  const { place, all, onChange } = props;
  const { login } = wordsOf(place.place);
  return (
    <PeopleField
      label={`Who can ask on ${place.name}`}
      people={place.askers.map((asker) => ({ key: asker, name: askerWords(asker, place.place) }))}
      disabled={props.disabled}
      add="Add a person"
      field={{ label: `Their ${place.name} ${login}`, placeholder: `Their ${login}` }}
      onAdd={(typed) => onChange(withAskers(all, typed, place.place))}
      onRemove={(gone) => onChange(all.filter((each) => each !== gone).join(','))}
    />
  );
}
