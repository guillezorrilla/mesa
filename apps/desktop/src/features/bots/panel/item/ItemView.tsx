import type { BotItemDetail } from '@mesa/core';
import { ArrowLeft, House } from 'lucide-react';
import { useEffect, useEffectEvent } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand, useRun } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { clock } from '@/lib/time/clock';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { useNavigate } from '@/lib/window/useNavigate';
import { linkName } from '../../activity/entryWords';
import { LinkIcon } from '../../activity/LinkIcon';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import { since } from '../../when';
import type { OpenRun } from '../ChatsTab';
import type { BotWork } from '../useBotWork';
import { FindingStep } from './FindingStep';
import { ItemAsk } from './ItemAsk';
import { StateMenu } from './StateMenu';
import { Timeline } from './Timeline';

const CHIP =
  'inline-flex max-w-full items-center gap-1.5 rounded-md border px-2 py-1 text-xs hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring';

/** Where and when the item was added, from its first entry. */
function added({ activity, createdAt }: BotItemDetail, work: BotWork, now: number) {
  const by = activity.find(({ kind }) => kind === 'added')?.by;
  const row = work.sessions.find(({ id }) => id === by);
  const spot =
    !row || row.home
      ? 'in Home chat'
      : row.slack
        ? 'in a Slack thread'
        : row.automation
          ? 'in a monitor check'
          : 'by a worker';
  const where = by === 'person' ? 'by you' : spot;
  const day = since(createdAt, now);
  return `Added ${where}, ${day === 'today' ? '' : `${day} `}${clock(createdAt)}`;
}

/**
 * One item in the place of the panel's lists: what it is, where it stands, who works on it, and all
 * that happened to it, with what it asks pinned under that.
 */
export function ItemView(props: {
  bots: Bots;
  work: BotWork;
  id: string;
  onRun?: OpenRun;
  onBack: () => void;
}) {
  const now = useNow();
  const { bots, work, id } = props;
  const { data: item, error, refresh } = useCommand('bots.item', { id });
  const call = useCall();
  const run = useRun();
  const navigate = useNavigate();
  const { act, acting } = useAct();
  useSessionEvents(() => void refresh());
  // Seen once shown, and again when something new happened while it shows.
  const see = useEffectEvent(async () => {
    const seen = await call('bots.itemSeen', { id });
    if (seen.ok) await Promise.all([refresh(), work.refresh()]);
  });
  const unread = item?.unread;
  useEffect(() => {
    if (unread) void see();
  }, [unread]);
  const both = {
    ...work,
    refresh: async () => void (await Promise.all([refresh(), work.refresh()])),
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="px-3 pt-3">
        <Button size="sm" variant="ghost" className="text-muted-foreground" onClick={props.onBack}>
          <ArrowLeft aria-hidden /> Back to {botLabel(work.bot.name)}
        </Button>
      </div>
      {!item ? (
        <Muted className="p-4" role={error ? 'alert' : undefined}>
          {error?.message ?? 'Loading the item...'}
        </Muted>
      ) : (
        <>
          <div className={cn('min-h-0 flex-1 overflow-y-auto', ABOVE_TOAST)}>
            <header className="space-y-2.5 border-b px-4 pt-2 pb-4">
              <h2 className="font-semibold text-base">
                <span className="font-normal text-muted-foreground tabular-nums">
                  #{item.number}
                </span>{' '}
                {item.title}
              </h2>
              <div className="flex flex-wrap items-center gap-2">
                <StateMenu
                  item={item}
                  disabled={acting}
                  onKind={(kind) =>
                    void act(async () => {
                      if (await run('bots.itemKind', { id, kind })) await both.refresh();
                      return undefined;
                    })
                  }
                  onMove={(state) =>
                    void act(async () => {
                      if (await run('bots.itemState', { id, state })) await both.refresh();
                      return undefined;
                    })
                  }
                />
                <Muted size="xs">{added(item, work, now)}</Muted>
              </div>
              {item.workers.length + item.links.length > 0 && (
                <ul aria-label="Workers and links" className="flex flex-wrap gap-1.5">
                  {item.workers.map((worker) => (
                    <li key={worker.id} className="min-w-0">
                      <button
                        type="button"
                        className={CHIP}
                        onClick={() => navigate?.({ kind: 'session', id: worker.id })}
                      >
                        {worker.state && <StateIcon state={worker.state} />}
                        <span className="truncate">{worker.name ?? worker.id}</span>
                      </button>
                    </li>
                  ))}
                  {item.links.map((link) => (
                    <li key={link.url} className="min-w-0">
                      <ExternalLink href={link.url} className={CHIP}>
                        <LinkIcon kind={link.kind} />
                        <span className="truncate">{linkName(link.url)}</span>
                      </ExternalLink>
                    </li>
                  ))}
                </ul>
              )}
            </header>
            <div className="space-y-4 p-4 text-sm">
              {((item.itemKind === 'finding' && item.group !== 'closed') || item.nextStep) && (
                <FindingStep key={id} item={item} bot={work.bot} />
              )}
              <dl className="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-x-2 gap-y-2">
                <dt className="text-muted-foreground">Chat</dt>
                <dd>
                  <button
                    type="button"
                    className="inline-flex items-center gap-1.5 hover:underline focus-visible:outline-2 focus-visible:outline-ring"
                    onClick={() => {
                      if (work.home) props.onRun?.(work.home.id);
                      void bots.openChat(work.bot.name);
                    }}
                  >
                    <House aria-hidden className="size-4" /> Home chat
                  </button>
                </dd>
                <dt className="text-muted-foreground">Done means</dt>
                <dd className="whitespace-pre-wrap break-words">{item.doneMeans ?? 'Not said'}</dd>
                {item.dependencies.length > 0 && (
                  <>
                    <dt className="text-muted-foreground">Waits on</dt>
                    <dd>
                      {item.dependencies.map((each) => `#${each.number} ${each.title}`).join(', ')}
                    </dd>
                  </>
                )}
              </dl>
              <h3 className="font-medium text-muted-foreground text-xs">Activity</h3>
              <Timeline activity={item.activity} />
            </div>
          </div>
          {item.needs.length > 0 && (
            <section
              aria-label="Needs you"
              className="max-h-[60%] shrink-0 space-y-4 overflow-y-auto border-state-waiting border-t bg-state-waiting/10 p-4 text-sm"
            >
              {item.needs.map((need) => (
                <ItemAsk key={JSON.stringify(need)} work={both} need={need} />
              ))}
            </section>
          )}
        </>
      )}
    </div>
  );
}
