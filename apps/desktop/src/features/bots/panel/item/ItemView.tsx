import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { ArrowLeft, House, Link } from 'lucide-react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { cn } from '@/lib/utils';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import { useCopyBotLink } from '../../useCopyBotLink';
import type { OpenRun } from '../chats/ChatsTab';
import { CloseAskingDialog } from '../pick/CloseAskingDialog';
import type { BotWork } from '../useBotWork';
import { DiscardFinding } from './finding/DiscardFinding';
import { FindingNews } from './finding/FindingNews';
import { FindingStep } from './finding/FindingStep';
import { ItemHeader } from './ItemHeader';
import { ItemLinks } from './ItemLinks';
import { ItemSection } from './ItemSection';
import { ItemStepper } from './ItemStepper';
import type { ItemSteps } from './itemSteps';
import { HandOver } from './state/HandOver';
import { StateMenu } from './state/StateMenu';
import { useItemActions } from './state/useItemActions';
import { CommentBox } from './talk/CommentBox';
import { ItemAsk } from './talk/ItemAsk';
import { Timeline } from './talk/Timeline';
import { useCommentKept } from './talk/useItemComment';

/** One item in the place of the panel's lists, with the way back and to the ones beside it. */
export function ItemView(props: {
  bots: Bots;
  work: BotWork;
  id: string;
  /** Its place in the list it was opened from; none when it was not opened from one. */
  steps?: ItemSteps;
  onRun?: OpenRun;
  /** What Back goes to, when that is not the bot's panel. */
  back?: string;
  onBack: () => void;
}) {
  const { bots, work, id, steps } = props;
  const view = useRef<HTMLElement>(null);
  const copyLink = useCopyBotLink();
  // The row it was opened by is gone, and so is a field that had the keyboard: its keys still work.
  // biome-ignore lint/correctness/useExhaustiveDependencies: each item is looked at again
  useEffect(() => {
    if (document.activeElement === document.body) view.current?.focus();
  }, [id]);
  return (
    <section
      ref={view}
      aria-label="Item"
      tabIndex={-1}
      className="flex min-h-0 flex-1 flex-col outline-none"
      onKeyDown={(event) => {
        const previous = pressed(event, FIXED_SHORTCUTS.previousItem);
        if (!previous && !pressed(event, FIXED_SHORTCUTS.nextItem)) return;
        event.preventDefault();
        (previous ? steps?.previous : steps?.next)?.();
      }}
    >
      <div className="flex items-center gap-2 px-2 pt-2 pb-1">
        <Button
          size="sm"
          variant="ghost"
          className="min-w-0 shrink text-muted-foreground"
          onClick={props.onBack}
        >
          <ArrowLeft aria-hidden />
          <span className="truncate">Back to {props.back ?? botLabel(work.bot.name)}</span>
        </Button>
        <span className="flex-1" />
        {steps && <ItemStepper steps={steps} />}
        <IconButton
          label="Copy link"
          icon={Link}
          onClick={() => void copyLink({ kind: 'bot-item', id })}
        />
        <Button
          size="sm"
          variant="ghost"
          className="text-muted-foreground"
          onClick={() => {
            if (work.home) props.onRun?.(work.home.id);
            void bots.openChat(work.bot.name);
          }}
        >
          <House aria-hidden /> <span className="@max-[26rem]:sr-only">Home chat</span>
        </Button>
      </div>
      <ItemBody key={id} bots={bots} work={work} id={id} />
    </section>
  );
}

/**
 * What the item is, where it stands, who works on it, and all that happened to it, with what it asks
 * pinned under that.
 */
function ItemBody({ bots, work, id }: { bots: Bots; work: BotWork; id: string }) {
  const { data: item, error, refresh } = useCommand('bots.item', { id });
  const call = useCall();
  const [discarding, setDiscarding] = useState(false);
  const [handing, setHanding] = useState(false);
  /** The end that waits for a word on the open gate. */
  const [ending, setEnding] = useState<string>();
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
  const commentKept = useCommentKept(id);
  const actions = useItemActions(work.bot, id, both.refresh);
  // A question and a gate have their own box, which answers them.
  const asks = item?.needs.some(({ kind }) => kind === 'gate' || kind === 'question');
  const findings = work.items?.findings?.filter((each) => each.id !== item?.id) ?? [];
  if (!item)
    return (
      <Muted className="p-4" role={error ? 'alert' : undefined}>
        {error?.message ?? 'Loading the item...'}
      </Muted>
    );
  return (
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
              actions={actions}
              onEndAsking={setEnding}
              onDiscard={() => setDiscarding(true)}
              onHand={() => setHanding(true)}
            />
          }
        />
        <FindingNews item={item} />
        {(item.itemKind === 'finding' ? item.group !== 'closed' : item.nextStep) && (
          <FindingStep
            key={id}
            item={item}
            bot={work.bot}
            onCheck={actions.acting ? undefined : actions.check}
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
      {ending && (
        <CloseAskingDialog
          asking={[item]}
          onAll={() => {
            setEnding(undefined);
            actions.move(ending, true);
          }}
          onCancel={() => setEnding(undefined)}
        />
      )}
      {discarding && (
        <DiscardFinding
          item={item}
          others={findings}
          onClose={() => setDiscarding(false)}
          onDone={both.refresh}
        />
      )}
      {handing && (
        <HandOver
          bots={bots}
          work={work}
          item={item}
          onClose={() => setHanding(false)}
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
          {asks && commentKept && (
            <Muted size="xs">Your unsent comment is kept until this is answered.</Muted>
          )}
        </section>
      )}
      {item.group !== 'closed' && !asks && <CommentBox work={both} id={id} />}
    </>
  );
}
