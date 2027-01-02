import { ListFilter } from 'lucide-react';
import type { ComponentProps } from 'react';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { IconButton } from './IconButton';

/** A filter button with a menu of what to leave in sight, several at once; none picked leaves all. */
export function FilterMenu<T extends string>({
  label,
  options,
  only,
  onOnly,
  size,
}: {
  label: string;
  options: readonly (readonly [T, string])[];
  only: readonly T[];
  onOnly: (only: readonly T[]) => void;
  size?: ComponentProps<typeof IconButton>['size'];
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton label={label} icon={ListFilter} size={size} active={only.length > 0} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {options.map(([option, name]) => (
          <DropdownMenuCheckboxItem
            key={option}
            checked={only.includes(option)}
            onCheckedChange={(on) =>
              onOnly(on ? [...only, option] : only.filter((each) => each !== option))
            }
          >
            {name}
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
