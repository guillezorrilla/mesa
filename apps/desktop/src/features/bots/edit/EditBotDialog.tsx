import type { BotDetail, ProjectRow } from '@mesa/core';
import { Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryState } from '@/components/status/RetryState';
import { said } from '@/components/status/Toast';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useRun } from '@/lib/calls/useCommand';
import { advisorsOf, isAdvisor } from '../advisor/advisors';
import { AvatarButton } from '../avatar/AvatarPicker';
import { BotDialogFrame } from '../BotDialogFrame';
import { botLabel, botName } from '../botName';
import { ScheduleTab } from '../panel/schedule/ScheduleTab';
import type { Bots } from '../useBots';
import { BotSettings } from './BotSettings';
import { BotWorkDialog } from './BotWorkDialog';
import { Waits } from './SettingLine';
import { useBotChange } from './useBotChange';

type Props = { bots: Bots; projects: readonly ProjectRow[] | undefined };

/** Edit bot, once its record and its note are read: not from an old read, which Save would write back. */
export function EditBotDialog(props: Props & { name: string }) {
  const call = useCall();
  const [read, setRead] = useState<{ bot?: BotDetail; failed?: string }>({});
  const [again, setAgain] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Try again reads it again.
  useEffect(() => {
    setRead({});
    void call('bots.show', { name: props.name }).then((reply) =>
      setRead(reply.ok ? { bot: reply.data } : { failed: reply.error.message }),
    );
  }, [call, props.name, again]);
  const refresh = async () => {
    const reply = await call('bots.show', { name: props.name });
    if (reply.ok)
      setRead((last) => ({
        bot: last.bot && {
          ...last.bot,
          rules: reply.data.rules,
          proactive: reply.data.proactive,
          goals: reply.data.goals,
          asks: reply.data.asks,
        },
      }));
    else setRead((last) => ({ ...last, failed: reply.error.message }));
    await props.bots.refresh();
  };
  if (read.bot)
    return <EditBot {...props} bot={read.bot} refresh={refresh} scheduleError={read.failed} />;
  return (
    <BotDialogFrame
      testId="edit-bot-dialog"
      title="Edit bot"
      description="Changes a bot's settings."
      onCancel={() => props.bots.closeDialog()}
      onSubmit={() => {}}
      left={null}
      footer={null}
    >
      <div className="grid h-full place-items-center">
        {read.failed ? (
          <RetryState message={read.failed} onRetry={() => setAgain(again + 1)} />
        ) : (
          <Working>Reading the bot</Working>
        )}
      </div>
    </BotDialogFrame>
  );
}

/**
 * One bot on one screen: who it is at the left, what it runs with, its workers and its limits at
 * the right, and one Save. What waits for its next session says so, and a change that lets it do
 * more unasked has to be ticked first.
 */
function EditBot({
  bots,
  projects,
  bot,
  refresh,
  scheduleError,
}: Props & { bot: BotDetail; refresh: () => Promise<void>; scheduleError?: string }) {
  const run = useRun();
  const { act, acting } = useAct();
  const draft = useBotChange(bot);
  const { words, edit, change, checked, refused } = draft;
  const [agreedTo, setAgreedTo] = useState('');
  const widens = checked?.widens.join(',') ?? '';
  // A yes is to what the warning says now: another widening asks again.
  const confirmation = JSON.stringify([
    widens,
    words.permissionMode,
    words.maxWorkers,
    words.advisorMode,
  ]);
  const agreed = !!widens && agreedTo === confirmation;
  const unagreed = !!widens && !agreed;
  const ready = change.length > 0 && !!checked && !unagreed;
  const waiting = checked?.changes.some(({ applies }) => applies === 'next-session');
  const waits = (key: string) =>
    checked?.changes.some((each) => each.key === key && each.applies === 'next-session');
  const close = () => bots.closeDialog();
  const save = () =>
    void act(async () => {
      if (!ready) return undefined;
      const saved = await run('bots.set', { name: bot.name, change, widen: agreed || undefined });
      if (!saved) return undefined;
      await bots.refresh();
      close();
      const kept = saved.changes.find(({ unchanged }) => unchanged?.length)?.unchanged;
      const modes = kept
        ? `. ${kept.length} running ${kept.length === 1 ? 'session keeps its' : 'sessions keep their'} permission mode until stopped.`
        : '';
      return said(`Saved ${botLabel(saved.name)}${modes}`, saved);
    });
  return (
    <BotDialogFrame
      testId="edit-bot-dialog"
      title="Edit bot"
      description={`Changes what ${bot.name} is, what it runs with and what it may do.`}
      onCancel={close}
      onSubmit={save}
      left={
        <>
          <AvatarButton avatar={words.avatar} size={96} onPick={(avatar) => edit({ avatar })} />
          <div className="space-y-2">
            <Label htmlFor="bot-name">Name</Label>
            <Input
              id="bot-name"
              value={words.name}
              aria-invalid={!botName(words.name)}
              onChange={({ target }) => edit({ name: target.value })}
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="bot-purpose">Purpose</Label>
            <Textarea
              id="bot-purpose"
              rows={7}
              value={words.purpose}
              onChange={({ target }) => edit({ purpose: target.value })}
            />
            {waits('purpose') && <Waits />}
          </div>
          <Button
            type="button"
            variant="ghost"
            className="mt-auto self-start px-0 text-destructive hover:bg-transparent hover:text-destructive hover:underline"
            onClick={() => bots.openDialog({ kind: 'remove', name: bot.name })}
          >
            <Trash2 aria-hidden /> Remove bot
          </Button>
        </>
      }
      footer={
        refused ? (
          <ErrorLine className="min-w-0 flex-1">{refused}</ErrorLine>
        ) : (
          <Muted size="xs" className="min-w-0 flex-1">
            {unagreed
              ? 'Tick the box to save.'
              : waiting
                ? 'What is marked waits for its next session. The rest applies now.'
                : ''}
          </Muted>
        )
      }
      dirty={change.length > 0}
      buttons={(cancel) => (
        <>
          <Button type="button" variant="outline" onClick={cancel}>
            Cancel
          </Button>
          <Button type="submit" data-testid="edit-bot-save" disabled={acting || !ready}>
            Save changes
          </Button>
        </>
      )}
    >
      <section className="mb-6 space-y-2 border-b pb-4" aria-label="Schedule and connectors">
        <div className="flex flex-wrap items-center gap-2">
          <h3 className="mr-auto font-semibold text-sm">Schedule and connectors</h3>
          <BotWorkDialog bot={bot} refresh={refresh} />
        </div>
        <Muted size="xs">
          Changes in this section save separately. Cancel only discards changes to the bot settings.
        </Muted>
        {scheduleError ? (
          <RetryState message={scheduleError} onRetry={refresh} />
        ) : (
          <ScheduleTab editing work={{ bot, detail: bot, refresh }} />
        )}
      </section>
      <BotSettings
        draft={draft}
        projects={projects}
        // An advisor has none.
        advisors={isAdvisor(bot) ? [] : advisorsOf(bots.bots)}
        advisor={isAdvisor(bot) ? bot : undefined}
        agreed={agreed}
        onAgree={(yes) => setAgreedTo(yes ? confirmation : '')}
      />
    </BotDialogFrame>
  );
}
