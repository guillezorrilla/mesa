import type { AutomationRun } from '@mesa/core';
import { crewTitle, upperFirst } from '@mesa/core/browser';
import { CircleX, Clock, Hash, MessageCircle } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { TRIGGERS } from '@/features/automations/rules/triggers';
import { useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import type { RunTab } from '../activity/useChatTabs';
import { BotAvatar } from '../avatar/BotAvatar';
import { lastWords } from '../botActivity';
import { ChatLine } from '../chats/ChatLine';
import { SeparateChats } from '../chats/SeparateChats';
import { checkWords, inTrouble } from '../checkResult';
import { type BotSession, type Bots, threadsOf } from '../useBots';
import { ChatSearch } from './ChatSearch';
import { ENDS } from './runWords';
import type { BotWork } from './useBotWork';

/** Opens a run beside the chat of `session`, or with none that chat itself. */
export type OpenRun = (session: string, run?: RunTab) => void;

/** The bot's conversations: its Home chat, its separate chats, the Slack threads it was asked in, and its rules' runs. */
export function ChatsTab(props: {
  bots: Bots;
  work: BotWork;
  onRun?: OpenRun;
  /** The session shown now. */
  shown: string;
  /** The run shown beside it, by its id; none shows the chat itself. */
  shownRun?: string;
}) {
  const { bots, work, onRun } = props;
  const { bot, home } = work;
  const [words, setWords] = useState('');
  const search = useDebouncedValue(words.trim(), 300);
  const { data, refresh } = useCommand('automations.status');
  useSessionEvents(() => void refresh());
  const checks = new Map<string, BotSession>();
  for (const row of work.sessions) {
    if (!row.automation || row.bot !== bot.name || row.resumedBy) continue;
    const prior = checks.get(row.automation.run);
    if (!prior || prior.startedAt < row.startedAt) checks.set(row.automation.run, row);
  }
  const runs = (data?.runs ?? [])
    .filter((run) => run.status !== 'pending' && (run.rule.bot === bot.name || checks.has(run.id)))
    .sort((a, b) => b.trigger.at.localeCompare(a.trigger.at));
  const threads = threadsOf(bot.name, bots.sessions);
  const openChat = () => {
    if (home) onRun?.(home.id);
    void bots.openChat(bot.name);
  };
  const runLine = (run: AutomationRun) => {
    const check = checks.get(run.id);
    const failed = run.status === 'failed' || inTrouble(check?.checked);
    const Icon = failed
      ? CircleX
      : run.trigger.kind === 'asked'
        ? MessageCircle
        : (TRIGGERS.find(([when]) => when === run.trigger.kind)?.[2] ?? Clock);
    const note = [ENDS[run.status], run.reason].filter(Boolean).join(': ');
    const checkId =
      check?.id ??
      (run.result?.check && typeof run.result.session === 'string'
        ? run.result.session
        : undefined);
    // A non-monitor chat resumed or gone since is the Home's now.
    const chat = checkId
      ? undefined
      : bots.sessions.some((row) => row.managed && row.id === run.result?.session && !row.resumedBy)
        ? (run.result?.session as string)
        : home?.id;
    return (
      <li key={run.id}>
        <ChatLine
          current={run.id === props.shownRun}
          icon={
            <Icon
              aria-hidden
              className={`mx-0.5 size-4 shrink-0 ${failed ? 'text-state-failed' : 'text-muted-foreground'}`}
            />
          }
          title={run.rule.name}
          said={
            checkWords(check?.checked) ?? (check?.lastReply ? lastWords(check) : upperFirst(note))
          }
          at={run.endedAt ?? run.trigger.at}
          onOpen={
            checkId
              ? () => {
                  onRun?.(checkId);
                  bots.openView({ kind: 'session', id: checkId });
                }
              : chat && onRun
                ? () => onRun(chat, { id: run.id, name: run.rule.name, note })
                : undefined
          }
        />
      </li>
    );
  };
  const open = (id: string) => {
    onRun?.(id);
    bots.openView({ kind: 'session', id });
  };
  const field = (
    <FilterField
      label="Find a chat or a worker"
      placeholder="Title, or words that were said"
      value={words}
      onChange={setWords}
    />
  );
  if (words.trim())
    return (
      <div className="space-y-3 px-2 py-3">
        {field}
        {search && (
          <ChatSearch
            key={search}
            name={bot.name}
            search={search}
            shown={props.shownRun ? undefined : props.shown}
            onOpen={open}
          />
        )}
      </div>
    );
  return (
    <div className="space-y-3 px-2 py-3">
      {field}
      <ChatLine
        current={!props.shownRun && props.shown === home?.id}
        icon={<BotAvatar avatar={bot.avatar} size={24} />}
        title="Home chat"
        said={lastWords(home)}
        at={home?.lastState.at}
        onOpen={openChat}
      />
      <SeparateChats
        bots={bots}
        bot={bot}
        shown={props.shownRun ? undefined : props.shown}
        onOpen={open}
      />
      {threads.length > 0 && (
        <FoldGroup name="Slack threads" count={threads.length} className="px-2">
          <CappedList
            items={threads}
            cap={12}
            noun="threads"
            className="-mx-2"
            render={(row) => (
              <li key={row.id}>
                <ChatLine
                  current={!props.shownRun && props.shown === row.id}
                  icon={
                    <Hash aria-hidden className="mx-0.5 size-4 shrink-0 text-muted-foreground" />
                  }
                  title={crewTitle(row)}
                  said={lastWords(row)}
                  at={row.lastState.at}
                  onOpen={() => open(row.id)}
                />
              </li>
            )}
          />
        </FoldGroup>
      )}
      <FoldGroup name="Runs" count={runs.length} className="px-2">
        {runs.length ? (
          <CappedList items={runs} cap={12} noun="runs" className="-mx-2" render={runLine} />
        ) : (
          <Muted size="xs">None of its rules has run yet.</Muted>
        )}
      </FoldGroup>
    </div>
  );
}
