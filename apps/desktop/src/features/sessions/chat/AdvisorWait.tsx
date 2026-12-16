import type { TreeRow } from '@mesa/core';
import { Hourglass } from 'lucide-react';
import { warningOf } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import { useAct } from '@/lib/useAct';
import { useCommand, useRun } from '@/lib/useCommand';
import { useSessionEvents } from '@/lib/useSessionEvents';

/** What the session's advisor has of it: a line above its composer while it waits for an answer. */
export function AdvisorWait({ row }: { row: TreeRow | undefined }) {
  const bots = useBotsContext();
  if (!row?.managed) return null;
  const id = row.advisor?.id;
  const bot = bots?.ofSession(row.id);
  const own = row.advisor?.from === 'session';
  const advisor = own
    ? bots?.bots?.find((each) => each.id === id)?.name
    : (bot?.advisor ?? bots?.bots?.find((each) => each.id === id)?.name);
  return advisor ? <Waits key={advisor} session={row.id} advisor={advisor} /> : null;
}

const WAITS = {
  question: 'an answer',
  plan: 'a go for its plan',
  'pull-request': 'a verdict on its pull request',
} as const;

function Waits({ session, advisor }: { session: string; advisor: string }) {
  const { data, refresh } = useCommand('advisor.log', { name: advisor });
  useSessionEvents(() => void refresh());
  const run = useRun();
  const { act, acting } = useAct();
  const entry = data?.find(
    ({ author, state, person }) =>
      author.session === session && (state === 'waiting' || (state === 'needs-you' && !person)),
  );
  if (!entry) return null;
  const who = entry.state === 'waiting' ? botLabel(advisor) : 'you';
  return (
    <div
      role="status"
      data-testid="advisor-wait"
      className="flex items-center gap-2 px-2 text-muted-foreground text-xs"
    >
      <Hourglass aria-hidden className="size-3.5 shrink-0" />
      <span className="min-w-0 flex-1 truncate">
        Waits for {WAITS[entry.kind]} from {who}
        {who === 'you' && `, in ${botLabel(advisor)}'s Needs you`}
      </span>
      {entry.kind === 'plan' && (
        <Button
          size="xs"
          variant="outline"
          disabled={acting}
          onClick={() =>
            void act(async () => {
              const done = await run('advisor.answer', { id: entry.id, answer: 'go' });
              await refresh();
              return done && warningOf(done);
            })
          }
        >
          Give the go
        </Button>
      )}
    </div>
  );
}
