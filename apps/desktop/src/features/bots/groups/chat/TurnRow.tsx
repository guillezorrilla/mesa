import { duration, waitingForInput } from '@mesa/core/browser';
import { Square, SquareArrowOutUpRight } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { useNow } from '@/lib/time/useNow';
import { BotAvatar } from '../../avatar/BotAvatar';
import { saysNow } from '../../botActivity';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import type { LiveTurn } from '../groupActivity';

/** A bot at its turn: what it says it is on and for how long, what it asks the person, and its stop. */
export function TurnRow(props: {
  turn: LiveTurn;
  bots: Bots;
  /** The item it has, when it says nothing of what it is on. */
  item?: string;
  acting: boolean;
  /** None for one that works by itself: its own chat stops it. */
  onStop?: () => void;
}) {
  const { turn, bots } = props;
  const now = useNow();
  const { row } = turn;
  const asks = row !== undefined && waitingForInput(row);
  const says = saysNow(row) ?? props.item;
  const label = botLabel(turn.bot);
  const bot = bots.named(turn.bot);
  const waits = turn.state === 'waiting';
  const seconds = turn.at ? Math.max(0, Math.round((now - Date.parse(turn.at)) / 1000)) : 0;
  return (
    <li className="flex gap-3" data-testid="group-turn">
      <span className="w-6 shrink-0 pt-0.5">
        {bot && (
          <BotAvatar
            avatar={bot.avatar}
            size={24}
            state={asks ? 'needs-you' : waits ? undefined : 'working'}
          />
        )}
      </span>
      <div className="min-w-0 flex-1 space-y-2">
        <div className="flex min-h-7 items-center gap-2 text-sm">
          <span className="font-medium">{label}</span>
          <span className={asks ? 'text-state-waiting text-xs' : 'text-muted-foreground text-xs'}>
            {asks
              ? 'needs you'
              : waits
                ? 'is next'
                : `is working${seconds ? `, ${duration(seconds)}` : ''}`}
          </span>
          <span className="ml-auto flex">
            {row && (
              <IconButton
                label={`See ${label} work`}
                icon={SquareArrowOutUpRight}
                size="icon-xs"
                onClick={() => bots.openView({ kind: 'session', id: row.id })}
              />
            )}
            {props.onStop && (
              <IconButton
                label={`Stop ${label}`}
                icon={Square}
                size="icon-xs"
                disabled={props.acting}
                onClick={props.onStop}
              />
            )}
          </span>
        </div>
        {asks ? (
          <PendingPromptCard quiet session={row.id} className="mx-0 mt-0" />
        ) : (
          says && <p className="text-muted-foreground text-sm">{says}</p>
        )}
      </div>
    </li>
  );
}
