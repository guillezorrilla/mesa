import { X } from 'lucide-react';
import { type RefObject, useEffect } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { useOptional } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import { ItemOrderContext } from '../activity/openItem';
import { HOME_GROUPS } from './home/homeGroups';
import { ItemRow } from './home/ItemRow';

/** Finds the bot's items by number, title and text, the closed ones too, in the place of the tabs. */
export function ItemSearch(props: {
  name: string;
  words: string;
  onWords: (words: string) => void;
  inputRef: RefObject<HTMLInputElement | null>;
  onClose: () => void;
}) {
  const { name, words, inputRef } = props;
  const search = useDebouncedValue(words.trim(), 200);
  useEffect(() => inputRef.current?.focus(), [inputRef]);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {/* biome-ignore lint/a11y/noStaticElementInteractions: Escape in the field leaves the search. */}
      <div
        className="flex items-center gap-1 px-4 pb-2"
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return;
          event.stopPropagation();
          props.onClose();
        }}
      >
        <FilterField
          ref={inputRef}
          label="Find an item"
          placeholder="Number, title or words in it"
          value={words}
          onChange={props.onWords}
        />
        <IconButton label="Close search" icon={X} onClick={props.onClose} />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-4">
        {search && <Found key={search} name={name} search={search} />}
      </div>
    </div>
  );
}

function Found({ name, search }: { name: string; search: string }) {
  const { data, error } = useOptional('bots.items', { name, search });
  const groups = HOME_GROUPS.filter(([group]) => data?.[group].length);
  if (!data) return <Muted>{error?.message ?? 'Searching...'}</Muted>;
  if (!groups.length) return <Muted>No item has those words.</Muted>;
  return (
    <ItemOrderContext value={groups.flatMap(([group]) => data[group].map(({ id }) => id))}>
      <div className="space-y-4">
        {groups.map(([group, label]) => (
          <FoldGroup key={group} name={label}>
            <ul>
              {data[group].map((item) => (
                <ItemRow key={item.id} item={item} />
              ))}
            </ul>
          </FoldGroup>
        ))}
      </div>
    </ItemOrderContext>
  );
}
