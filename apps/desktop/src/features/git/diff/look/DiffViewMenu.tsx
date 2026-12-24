import { Settings2 } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { DiffLayout } from '../GitDiffRows';
import type { DiffLook } from './diffLook';

const SWITCHES = [
  ['whitespace', 'Show whitespace'],
  ['ignoreSpace', 'Hide whitespace changes'],
  ['wrap', 'Word wrap'],
  ['numbers', 'Line numbers'],
  ['collapse', 'Collapse unchanged lines'],
] as const;

/** The view menu of a diff: side by side or not, and each way its lines are drawn. */
export function DiffViewMenu(props: {
  look: DiffLook;
  /** The layout in use when none was picked. */
  layout: DiffLayout;
  onChange: (part: Partial<DiffLook>) => void;
  /** A patch read once and for all (a pull request's): what needs another read of it is left out. */
  fixed?: boolean;
  onRefresh?: () => void;
}) {
  const { look, onChange } = props;
  const side = (look.layout ?? props.layout) === 'side-by-side';
  // A change is seen in the diff behind, and another may follow: the menu stays.
  const stay = (event: Event) => event.preventDefault();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton label="How the diff looks" icon={Settings2} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuCheckboxItem
          checked={side}
          onSelect={stay}
          onCheckedChange={(on) => onChange({ layout: on ? 'side-by-side' : 'inline' })}
        >
          Side by side
        </DropdownMenuCheckboxItem>
        {SWITCHES.filter(
          ([name]) => !props.fixed || (name !== 'ignoreSpace' && name !== 'collapse'),
        ).map(([name, label]) => (
          <DropdownMenuCheckboxItem
            key={name}
            checked={look[name]}
            onSelect={stay}
            onCheckedChange={(on) => onChange({ [name]: on })}
          >
            {label}
          </DropdownMenuCheckboxItem>
        ))}
        {props.onRefresh && (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={props.onRefresh}>Read the changes again</DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
