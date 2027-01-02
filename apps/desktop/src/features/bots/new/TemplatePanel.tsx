import type { BotSuggestion } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { BookOpen, Check, History, Pencil, Plug } from 'lucide-react';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Switch } from '@/components/ui/switch';
import { MonitorScope } from '@/features/automations/rules/monitors/MonitorScope';
import { AS_TYPED } from '@/lib/text/asTyped';
import { AdvisesField } from '../advisor/AdvisesField';
import { AdvisorModeField } from '../advisor/AdvisorModeField';
import { AvatarButton } from '../avatar/AvatarPicker';
import { SettingLine } from '../edit/SettingLine';
import type { Bots } from '../useBots';
import { longDay } from '../when';
import { GoalField } from './GoalField';
import { ConnectNeed, NeedRow } from './NeedRow';
import { TemplateRuleRow } from './TemplateRuleRow';
import { TicketViewField } from './TicketViewField';
import type { NewBot, Start } from './useNewBot';

/**
 * A template or a suggestion as the bot it makes: who it is, its goal, what it does, and what it
 * comes with, its work switched on and its check-ins off.
 */
export function TemplatePanel(props: {
  bot: NewBot;
  bots: Bots;
  start: Start;
  onDismiss: (suggestion: BotSuggestion) => void;
  /** Closes New bot to connect something on another screen. */
  onLeave: () => void;
  /** The registered projects, by name. */
  projects: readonly string[];
  /** Why its agent cannot only read. */
  noRead: string | undefined;
}) {
  const { bot, start } = props;
  const { monitor } = bot;
  const { template, suggestion } = start;
  const connectors = template.connectors ?? [];
  const pickView = bot.tickets && !bot.view && bot.project === GENERAL_PROJECT;
  const missing = template.needs.filter((need) => !need.ready && !pickView);
  const asksFirst =
    template.permissionMode === 'read' &&
    props.noRead &&
    `It will ask first instead of only reading: ${props.noRead}.`;
  const timed = template.rules.some(({ checkIn, when }) => !checkIn && when === 'cron');
  return (
    <div className="space-y-4" data-testid="new-bot-template">
      <div className="flex items-start gap-5">
        <AvatarButton avatar={bot.avatar} size={64} onPick={(avatar) => bot.edit({ avatar })} />
        <div className="min-w-0 flex-1 space-y-1.5 pt-1">
          <div className="flex w-fit max-w-full items-center gap-2 border-b border-dashed border-muted-foreground focus-within:border-ring focus-within:border-solid">
            <input
              {...AS_TYPED}
              id="new-bot-name"
              aria-label="Name"
              aria-invalid={!!bot.wrong}
              aria-describedby="new-bot-name-note"
              className="field-sizing-content min-w-24 border-muted-foreground max-w-full bg-transparent pb-1 font-semibold text-xl outline-none"
              value={bot.typed}
              onChange={(event) => bot.edit({ name: event.target.value })}
            />
            <Pencil aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          </div>
          <Muted id="new-bot-name-note">{bot.wrong ?? template.pitch}</Muted>
        </div>
      </div>
      {suggestion && (
        <Reason suggestion={suggestion} onDismiss={() => props.onDismiss(suggestion)} />
      )}
      {bot.tickets && <TicketViewField bot={bot} />}
      {pickView && bot.views.data?.length === 0 && (
        <Button
          type="button"
          size="sm"
          variant="outline"
          onClick={() => {
            props.onLeave();
            props.bots.openView({ kind: 'tasks' });
          }}
        >
          Open Tasks
        </Button>
      )}
      {missing.length > 0 && (
        <div
          data-testid="new-bot-missing"
          className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-md border border-state-waiting/50 bg-state-waiting/10 px-3 py-2 text-sm"
        >
          <p role="status" className="min-w-48 flex-1">
            {bot.later
              ? timed
                ? 'You can create this bot now. Turn on scheduled work after connecting '
                : 'This bot starts watching once you connect '
              : 'Choose a project below to connect '}
            {missing
              .map(({ need, label }) =>
                need === 'tracker' && label === 'Tracker' ? 'a tracker' : label,
              )
              .join(', ')}
            .
          </p>
          {missing.map((need) => (
            <ConnectNeed
              key={need.need}
              need={need}
              project={bot.project}
              bots={props.bots}
              onLeave={props.onLeave}
            />
          ))}
        </div>
      )}
      {/* One box at a time: under what it still needs, this is a line. */}
      {asksFirst &&
        (missing.length > 0 ? (
          <Muted size="xs">Its runs may stop and wait for you. {asksFirst}</Muted>
        ) : (
          <Notice tone="warning" title="Its runs may stop and wait for you">
            <p>{asksFirst}</p>
          </Notice>
        ))}
      {monitor && !suggestion && (
        <div className="space-y-1">
          <MonitorScope
            allowStatus
            optional
            rows={bot.sources}
            onChange={(sources) => bot.edit({ sources })}
            watch={bot.watch}
            onWatch={(watch) => bot.edit({ watch })}
          />
          <Muted size="xs">
            Choose an agent with access.{' '}
            {template.permissionMode === 'trust' && 'Trust allows commands and edits. '}Check access
            in Schedule with Run now.
          </Muted>
        </div>
      )}
      <GoalField rows={1} goal={bot.goal} onGoal={(goal) => bot.edit({ goal })} />
      {bot.advisorMode && (
        <AdvisorModeField
          mode={bot.advisorMode}
          onChange={(advisorMode) => bot.edit({ advisorMode })}
        />
      )}
      {bot.advisor && (
        <AdvisesField
          mode={bot.advisorMode}
          id="new-bot-advises"
          value={bot.advises}
          project={bot.project === GENERAL_PROJECT ? undefined : bot.project}
          projects={props.projects}
          onChange={(advises) => bot.edit({ advises })}
        />
      )}
      {template.overview && (
        <SettingLine
          label="See how your other bots stand"
          htmlFor="new-bot-overview"
          hint="It needs this for its summary. It sees titles and states, never their chats or memory."
          control={
            <Switch
              id="new-bot-overview"
              checked={bot.overview}
              onCheckedChange={(overview) => bot.edit({ overview })}
            />
          }
        />
      )}
      <section aria-label="What it does" className="space-y-2">
        <h3 className="font-semibold text-sm">What it does</h3>
        <ul className="space-y-1">
          {template.does.map((line) => (
            <li key={line} className="flex gap-2.5 text-sm">
              <Check aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" /> {line}
            </li>
          ))}
        </ul>
      </section>
      {[template.rules, template.skills, template.needs, connectors].some(
        (all) => all.length > 0,
      ) && (
        <section aria-label="Comes with" className="space-y-2">
          <div className="flex items-baseline justify-between gap-4">
            <h3 className="font-semibold text-sm">Comes with</h3>
            {template.rules.length > 0 && (
              <Muted size="xs">Enabled rules run automatically and use your plan</Muted>
            )}
          </div>
          <ul className="divide-y rounded-md border">
            {template.rules.map((rule) => (
              <TemplateRuleRow
                key={rule.name}
                rule={rule}
                bot={bot}
                selectedView={pickView || !!bot.view}
              />
            ))}
            {!pickView &&
              template.needs.map((need) => (
                <NeedRow key={need.need} need={need} project={bot.project} />
              ))}
            {connectors.length > 0 && (
              <li className="flex items-center gap-3 px-3 py-2.5" data-testid="bot-connectors">
                <Plug aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <div className="min-w-0 flex-1">
                  <p className="font-medium text-sm">{connectors.join(', ')}</p>
                  <Muted size="xs">
                    Read with the apps your agent has. It says which are missing and works without
                    them.
                  </Muted>
                </div>
              </li>
            )}
            {template.skills.map((skill) => (
              <li key={skill} className="flex items-center gap-3 px-3 py-2 text-sm">
                <BookOpen aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1 font-medium">{skill}</span>
                <Muted size="xs">Skill, included</Muted>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

/** Why Mesa suggests it: the sessions that asked for the same work. */
function Reason(props: { suggestion: BotSuggestion; onDismiss: () => void }) {
  const { sessions, since } = props.suggestion;
  const more = sessions.length - 2;
  return (
    <div
      data-testid="new-bot-reason"
      className="flex items-start gap-3 rounded-md bg-state-waiting/12 px-3 py-2.5"
    >
      <History aria-hidden className="mt-0.5 size-4 shrink-0" />
      <div className="min-w-0 flex-1" title={sessions.map(({ title }) => title).join('\n')}>
        <p className="font-medium text-sm">
          You started {sessions.length} sessions like this since {longDay(since)}
        </p>
        <Muted size="xs">
          {sessions
            .slice(0, 2)
            .map(({ title }) => title)
            .join(', ')}
          {more > 0 && `, and ${more} more`}
        </Muted>
      </div>
      <Button type="button" variant="ghost" size="sm" onClick={props.onDismiss}>
        Dismiss
      </Button>
    </div>
  );
}
