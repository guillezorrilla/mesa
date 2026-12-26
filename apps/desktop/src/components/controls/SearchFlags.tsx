import { CaseSensitive, type LucideIcon, Regex, WholeWord } from 'lucide-react';
import { IconButton } from './IconButton';

export type SearchFlag = 'case' | 'word' | 'regex';

const FLAGS: [SearchFlag, string, LucideIcon][] = [
  ['case', 'Match case', CaseSensitive],
  ['word', 'Whole word', WholeWord],
  ['regex', 'Regular expression', Regex],
];

/** How a search field reads its words: a toggle for each of the flags that `value` has. */
export function SearchFlags(props: {
  value: Partial<Record<SearchFlag, boolean>>;
  onChange: (flag: SearchFlag, on: boolean) => void;
}) {
  return FLAGS.map(([flag, label, icon]) => {
    const on = props.value[flag];
    return (
      on !== undefined && (
        <IconButton
          key={flag}
          size="icon-xs"
          label={label}
          icon={icon}
          active={on}
          className={on ? 'bg-state-working/15' : undefined}
          onClick={() => props.onChange(flag, !on)}
        />
      )
    );
  });
}
