import { CappedList } from '@/components/CappedList';
import { FoldGroup } from '@/components/FoldGroup';

/** Things a move leaves or names, folded, each with why. */
export function MoveList(props: {
  name: string;
  items: readonly { key: string; title: string; why?: string }[];
  open?: boolean;
}) {
  if (props.items.length === 0) return null;
  return (
    <FoldGroup name={props.name} count={props.items.length} folded={!props.open}>
      <CappedList
        items={props.items}
        cap={8}
        noun="things"
        className="space-y-1 pl-6 text-xs"
        render={(item) => (
          <li key={item.key} className="break-words">
            {item.title}
            {item.why && <span className="text-muted-foreground">: {item.why}</span>}
          </li>
        )}
      />
    </FoldGroup>
  );
}
