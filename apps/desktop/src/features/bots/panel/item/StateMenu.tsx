import type { BotItem } from '@mesa/core';
import { AlarmClockOff, ChevronDown, RefreshCw, Send } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { FINDING, itemMark, MARKS } from './itemState';
import { SnoozeMenu } from './SnoozeMenu';
import type { ItemActions } from './useItemActions';

/** The states a person moves an item to; `pending` is planned again. */
const TO = [
  ['pending', MARKS.ready],
  ['running', MARKS.running],
  ['succeeded', MARKS.succeeded],
  ['failed', MARKS.failed],
  ['cancelled', MARKS.cancelled],
] as const;

/** An item's state, where it can be moved, and what else a person does with a finding. */
export function StateMenu(props: {
  item: BotItem;
  actions: ItemActions;
  /** Asks before `state` ends an item whose gate is open. */
  onEndAsking: (state: string) => void;
  /** Asks why a finding needs no fix. */
  onDiscard: () => void;
  /** Asks who takes it. */
  onHand: () => void;
}) {
  const { actions } = props;
  const finding = props.item.itemKind === 'finding';
  const asks = props.item.needs.some(({ kind }) => kind === 'gate');
  // A finding is not work that fails, and one is discarded with a reason.
  const states = TO.filter(([state]) => !finding || (state !== 'failed' && state !== 'cancelled'));
  const { icon: Icon, ink, label } = itemMark(props.item);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="xs"
          variant="outline"
          disabled={actions.acting}
          aria-label={`State: ${label}`}
        >
          <Icon aria-hidden className={ink} /> {label} <ChevronDown aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {props.item.group === 'planned' && (
          <DropdownMenuItem onSelect={() => actions.kind('finding')}>
            <FINDING.icon aria-hidden className={FINDING.ink} /> Move to Findings
          </DropdownMenuItem>
        )}
        {states.map(([state, mark]) =>
          state === 'pending' && props.item.group === 'findings' ? (
            <DropdownMenuItem key={state} onSelect={() => actions.kind('planned')}>
              <mark.icon aria-hidden className={mark.ink} /> Move to Planned
            </DropdownMenuItem>
          ) : (
            <DropdownMenuItem
              key={state}
              disabled={mark.label === label}
              onSelect={() =>
                asks && state !== 'pending' && state !== 'running'
                  ? props.onEndAsking(state)
                  : actions.move(state)
              }
            >
              <mark.icon aria-hidden className={mark.ink} />{' '}
              {state === 'pending' && props.item.itemKind === 'finding'
                ? 'Return to Findings'
                : mark.label}
            </DropdownMenuItem>
          ),
        )}
        {props.item.group !== 'closed' && (
          <>
            {finding && (
              <DropdownMenuItem onSelect={props.onDiscard}>
                <MARKS.cancelled.icon aria-hidden className={MARKS.cancelled.ink} /> Discard...
              </DropdownMenuItem>
            )}
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={props.onHand}>
              <Send aria-hidden className="text-muted-foreground" /> Hand over...
            </DropdownMenuItem>
            {finding && (
              <DropdownMenuItem onSelect={actions.check}>
                <RefreshCw aria-hidden className="text-muted-foreground" /> Check again now
              </DropdownMenuItem>
            )}
            {props.item.snoozedUntil ? (
              <DropdownMenuItem onSelect={() => actions.snooze()}>
                <AlarmClockOff aria-hidden className="text-muted-foreground" /> End snooze
              </DropdownMenuItem>
            ) : (
              <SnoozeMenu onSnooze={actions.snooze} />
            )}
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
