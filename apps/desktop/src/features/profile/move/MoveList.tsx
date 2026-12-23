import { upperFirst } from '@mesa/core/browser';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { kindIcon } from './moveWords';

export type Listed = { key: string; title: string; why?: string };

/** Things a move takes, leaves or names, folded, each with why. */
export function MoveList(props: { name: string; items: readonly Listed[]; open?: boolean }) {
  if (props.items.length === 0) return null;
  return (
    <FoldGroup name={props.name} count={props.items.length} folded={!props.open}>
      <CappedList
        items={props.items}
        cap={8}
        noun="things"
        className="space-y-1.5 py-1 pl-6 text-xs leading-5"
        render={(item) => {
          const Icon = kindIcon(item.key.split(':')[0] ?? '');
          return (
            <li key={item.key} className="flex gap-2">
              <Icon aria-hidden className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
              <span className="min-w-0 break-words">
                {item.title}
                {item.why && (
                  <span className="block text-muted-foreground">{upperFirst(item.why)}</span>
                )}
              </span>
            </li>
          );
        }}
      />
    </FoldGroup>
  );
}
