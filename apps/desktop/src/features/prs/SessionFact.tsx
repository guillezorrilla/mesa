import type { PrSession, TreeRow } from '@mesa/core';
import { reportedState } from '@mesa/core/browser';
import { AgentMark } from '@/components/figures/AgentMark';
import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { useBotsContext } from '@/features/bots/useBots';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { stateTone } from '@/features/sessions/state/stateTone';
import { cn } from '@/lib/utils';
import { useNavigate } from '@/lib/window/useNavigate';
import { whoIs } from './reviewSessions';

/**
 * The session behind a pull request, the newest of `sessions`, with its state on the board now; opens
 * it. The others are a number that names them.
 */
export function SessionFact(props: {
  sessions: readonly PrSession[];
  /** The board's sessions. */
  board: readonly TreeRow[];
}) {
  const navigate = useNavigate();
  const [session, ...others] = props.sessions;
  if (!session) return null;
  const who = whoIs(session);
  // One bot may have several, told apart by their own names.
  const more = others
    .map((one) => (one.bot && one.name ? `${whoIs(one)}: ${one.name}` : whoIs(one)))
    .join(', ');
  const row = props.board.find(({ id }) => id === session.id);
  const state = row ? reportedState(row) : session.ended;
  const shown = (
    <>
      <span className="flex min-w-0 items-center gap-1.5">
        <SessionMark session={session} />
        <span className="truncate group-hover/session:underline">{who}</span>
      </span>
      {state && (
        <span className={cn('flex min-w-0 items-center gap-1 text-xs', stateTone(state).ink)}>
          <span aria-hidden className="flex">
            <StateIcon state={state} />
          </span>
          <span className="truncate">{stateTone(state).label}</span>
        </span>
      )}
    </>
  );
  const look = 'grid min-w-0 gap-0.5 text-left';
  return (
    <span data-testid="pr-session" className="flex min-w-0 items-center gap-1.5">
      {session.gone || !navigate ? (
        <span title={who} className={look}>
          {shown}
        </span>
      ) : (
        <button
          type="button"
          title={`Open ${who}`}
          className={cn(
            look,
            'group/session rounded-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80',
          )}
          onClick={() => navigate({ kind: 'session', id: session.id })}
        >
          {shown}
        </button>
      )}
      {others.length > 0 && (
        <span title={more} className="shrink-0 text-muted-foreground text-xs">
          <span aria-hidden>+{others.length}</span>
          <span className="sr-only">{more}</span>
        </span>
      )}
    </span>
  );
}

/** Its bot's picture, else its agent's logo; the name beside it says the same. */
function SessionMark({ session }: { session: PrSession }) {
  const bot = useBotsContext()?.named(session.bot);
  if (!bot) return <AgentMark agent={session.agent ?? 'claude'} />;
  return (
    <span aria-hidden className="flex">
      <BotAvatar avatar={bot.avatar} size={16} />
    </span>
  );
}
