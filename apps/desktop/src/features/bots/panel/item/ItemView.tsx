import { ArrowLeft, House } from 'lucide-react';
import { useEffect, useEffectEvent, useState } from 'react';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand, useRun } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { cn } from '@/lib/utils';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import type { OpenRun } from '../ChatsTab';
import type { BotWork } from '../useBotWork';
import { DiscardFinding } from './DiscardFinding';
import { FindingNews } from './FindingNews';
import { FindingStep } from './FindingStep';
import { ItemAsk } from './ItemAsk';
import { ItemHeader } from './ItemHeader';
import { ItemLinks } from './ItemLinks';
import { ItemSection } from './ItemSection';
import { StateMenu } from './StateMenu';
import { Timeline } from './Timeline';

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
  const { bots, work, id } = props;
  const { data: item, error, refresh } = useCommand('bots.item', { id });
  const call = useCall();
  const run = useRun();
  const { act, acting } = useAct();
  const [discarding, setDiscarding] = useState(false);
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
      <div className="flex items-center justify-between gap-2 px-2 pt-2 pb-1">
        <Button
          size="sm"
          variant="ghost"
          className="min-w-0 shrink text-muted-foreground"
          onClick={props.onBack}
        >
          <ArrowLeft aria-hidden />
          <span className="truncate">Back to {botLabel(work.bot.name)}</span>
        </Button>
        <Button
          size="sm"
          variant="ghost"
          className="text-muted-foreground"
          onClick={() => {
            if (work.home) props.onRun?.(work.home.id);
            void bots.openChat(work.bot.name);
          }}
        >
          <House aria-hidden /> Home chat
        </Button>
      </div>
      {!item ? (
        <Muted className="p-4" role={error ? 'alert' : undefined}>
          {error?.message ?? 'Loading the item...'}
        </Muted>
      ) : (
        <>
          <div
            className={cn(
              'min-h-0 flex-1 space-y-6 overflow-y-auto px-4 pt-2 pb-6 text-sm',
              ABOVE_TOAST,
            )}
          >
            <ItemHeader
              item={item}
              work={work}
              state={
                <StateMenu
                  item={item}
                  disabled={acting}
                  onDiscard={() => setDiscarding(true)}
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
              }
            />
            <FindingNews item={item} />
            {(item.itemKind === 'finding' ? item.group !== 'closed' : item.nextStep) && (
              <FindingStep
                key={id}
                item={item}
                bot={work.bot}
                onDiscard={() => setDiscarding(true)}
              />
            )}
            <ItemSection name="Done means">
              <p className="whitespace-pre-wrap break-words leading-relaxed">
                {item.doneMeans ?? 'Not said'}
              </p>
            </ItemSection>
            {item.dependencies.length > 0 && (
              <ItemSection name="Waits on">
                <p>{item.dependencies.map((each) => `#${each.number} ${each.title}`).join(', ')}</p>
              </ItemSection>
            )}
            <ItemLinks item={item} />
            <ItemSection name="Activity">
              <Timeline activity={item.activity} />
            </ItemSection>
          </div>
          {discarding && (
            <DiscardFinding
              item={item}
              onClose={() => setDiscarding(false)}
              onDone={both.refresh}
            />
          )}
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
