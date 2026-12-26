import { Check } from 'lucide-react';
import type { ReactNode } from 'react';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';

/** One of a menu's choices, of which one is checked. */
export function ChoiceMenuItem(props: {
  checked: boolean;
  title?: string;
  onSelect: () => void;
  children: ReactNode;
}) {
  return (
    <DropdownMenuItem
      role="menuitemradio"
      aria-checked={props.checked}
      title={props.title}
      onSelect={props.onSelect}
    >
      {props.children}
      {props.checked && <Check aria-hidden className="ml-auto size-4 shrink-0 text-primary" />}
    </DropdownMenuItem>
  );
}
