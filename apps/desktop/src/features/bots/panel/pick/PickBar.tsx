import { ChevronDown, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { FINDING, MARKS } from '../item/state/itemState';
import { SnoozeChoices } from '../item/state/SnoozeMenu';
import type { PickItems } from './usePickItems';

const PLACES = [
  ['planned', { ...MARKS.ready, label: 'Planned' }],
  ['finding', { ...FINDING, label: 'Findings' }],
  ['running', MARKS.running],
] as const;
const ENDS = [
  ['done', MARKS.succeeded],
  ['cancelled', MARKS.cancelled],
] as const;

/** How many items are selected, and what is done to them together. */
export function PickBar({ pick, onLeave }: { pick: PickItems; onLeave: () => void }) {
  const { chosen, acting } = pick;
  const menu = (name: string, children: ReactNode) => (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button size="xs" variant="outline" disabled={acting || !chosen.length}>
          {name} <ChevronDown aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="start">
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <IconButton label="Stop selecting (Esc)" icon={X} className="-ml-2" onClick={onLeave} />
      <span role="status" className="mr-auto whitespace-nowrap text-sm tabular-nums">
        {acting ? 'Changing...' : `${chosen.length} selected`}
      </span>
      {menu(
        'Move to',
        PLACES.map(([to, mark]) => (
          <DropdownMenuItem key={to} onSelect={() => pick.move(to)}>
            <mark.icon aria-hidden className={mark.ink} /> {mark.label}
          </DropdownMenuItem>
        )),
      )}
      {menu(
        'Snooze',
        <>
          <SnoozeChoices onSnooze={pick.snooze} />
          {chosen.some(({ snoozedUntil }) => snoozedUntil) && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => pick.snooze()}>End snooze</DropdownMenuItem>
            </>
          )}
        </>,
      )}
      {menu(
        'Close',
        ENDS.map(([how, mark]) => (
          <DropdownMenuItem key={how} onSelect={() => pick.close(how)}>
            <mark.icon aria-hidden className={mark.ink} /> As {mark.label.toLowerCase()}
          </DropdownMenuItem>
        )),
      )}
    </div>
  );
}
