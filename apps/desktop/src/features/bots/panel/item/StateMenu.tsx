import type { BotItem } from '@mesa/core';
import { ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { itemMark, MARKS } from './itemState';

/** The states a person moves an item to; `pending` is planned again. */
const TO = [
  ['pending', MARKS.ready],
  ['running', MARKS.running],
  ['succeeded', MARKS.succeeded],
  ['failed', MARKS.failed],
  ['cancelled', MARKS.cancelled],
] as const;

/** An item's state, and where it can be moved. */
export function StateMenu(props: {
  item: BotItem;
  disabled: boolean;
  onMove: (state: string) => void;
  onKind: (kind: 'finding' | 'planned') => void;
}) {
  const { icon: Icon, ink, label } = itemMark(props.item);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="xs"
          variant="outline"
          disabled={props.disabled}
          aria-label={`State: ${label}`}
        >
          <Icon aria-hidden className={ink} /> {label} <ChevronDown aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {props.item.group === 'planned' && (
          <DropdownMenuItem onSelect={() => props.onKind('finding')}>
            Move to Findings
          </DropdownMenuItem>
        )}
        {TO.map(([state, mark]) =>
          state === 'pending' && props.item.group === 'findings' ? (
            <DropdownMenuItem key={state} onSelect={() => props.onKind('planned')}>
              Move to Planned
            </DropdownMenuItem>
          ) : (
            <DropdownMenuItem
              key={state}
              disabled={mark.label === label}
              onSelect={() => props.onMove(state)}
            >
              <mark.icon aria-hidden className={mark.ink} />{' '}
              {state === 'pending' && props.item.itemKind === 'finding'
                ? 'Return to Findings'
                : mark.label}
            </DropdownMenuItem>
          ),
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
