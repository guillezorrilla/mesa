import type { BotSuggestion } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { BookOpen, Check, Clock, History, Pencil, Zap } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Switch } from '@/components/ui/switch';
import { MonitorScope } from '@/features/automations/rules/monitors/MonitorScope';
import { SchedulePicker } from '@/features/automations/rules/SchedulePicker';
import { AS_TYPED } from '@/lib/text/asTyped';
import { AdvisesField } from '../advisor/AdvisesField';
import { modeLabels } from '../advisor/advisors';
import { AvatarButton } from '../avatar/AvatarPicker';
import type { Bots } from '../useBots';
import { longDay } from '../when';
import { GoalField } from './GoalField';
import { ConnectNeed, NeedRow } from './NeedRow';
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
}) {
  const { bot, start } = props;
  const { monitor } = bot;
  const { template, suggestion } = start;
  const pickView = bot.tickets && !bot.view && bot.project === GENERAL_PROJECT;
  const missing = template.needs.filter((need) => !need.ready && !pickView);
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
            {missing.map((need) => need.label).join(', ')}.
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
      {monitor && !suggestion && (
        <div className="space-y-1">
          <MonitorScope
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
        <section className="space-y-2">
          <h3 className="font-semibold text-sm">Advisor mode</h3>
          <SegmentedControl
            wide
            label="Advisor mode"
            options={[
              ['questions', modeLabels.questions],
              ['plans', modeLabels.plans],
              ['lead', modeLabels.lead],
            ]}
            value={bot.advisorMode}
            onChange={(advisorMode) => bot.edit({ advisorMode })}
          />
          <Muted size="xs">
            {bot.advisorMode === 'questions'
              ? 'Sessions work independently and ask for a final decision when stuck.'
              : bot.advisorMode === 'plans'
                ? 'Answers questions and checks plans before work starts.'
                : 'Checks plans, assigns work to workers, tracks reports and resolves conflicts.'}
          </Muted>
          {bot.advisorMode !== 'questions' && (
            <Muted size="xs">
              Claude Code waits for plan approval before editing. Other agents are asked to wait.
            </Muted>
          )}
        </section>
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
      {(template.rules.length > 0 || template.skills.length > 0 || template.needs.length > 0) && (
        <section aria-label="Comes with" className="space-y-2">
          <div className="flex items-baseline justify-between gap-4">
            <h3 className="font-semibold text-sm">Comes with</h3>
            {template.rules.length > 0 && (
              <Muted size="xs">Enabled rules run automatically and use your plan</Muted>
            )}
          </div>
          <ul className="divide-y rounded-md border">
            {template.rules.map((rule) => (
              <RuleRow
                key={rule.name}
                disabled={bot.blocked(rule)}
                icon={rule.when === 'cron' || rule.schedule || rule.optional ? <Clock /> : <Zap />}
                says={
                  (pickView || bot.view) && rule.when === 'ticket' && !rule.optional
                    ? 'When a new ticket appears in the selected view'
                    : rule.says
                }
                schedule={
                  rule.schedule && !suggestion ? (
                    <SchedulePicker
                      initial={rule.schedule}
                      value={bot.schedules[rule.name] ?? rule.schedule}
                      disabled={bot.blocked(rule)}
                      suffix={rule.when === 'ticket' ? ' if tickets changed' : undefined}
                      onChange={(cron) =>
                        bot.edit({ schedules: { ...bot.schedules, [rule.name]: cron } })
                      }
                    />
                  ) : undefined
                }
                note={
                  rule.checkIn && rule.schedule ? 'Looks at its goals and writes to you' : rule.note
                }
                action={
                  template.id === 'ticket-triage' &&
                  rule.name === 'related-changes' &&
                  !suggestion ? (
                    <div className="mt-2 space-y-1.5">
                      <SegmentedControl
                        label="Related ticket updates"
                        className="w-fit"
                        options={[
                          ['suggest', 'Suggest in chat'],
                          ['update', 'Update tickets'],
                        ]}
                        value={bot.updateTickets ? 'update' : 'suggest'}
                        onChange={(mode) => bot.edit({ updateTickets: mode === 'update' })}
                      />
                      <Muted size="xs">
                        {bot.updateTickets
                          ? bot.on.includes(rule.name)
                            ? 'Automatically edits only related ticket descriptions and links.'
                            : 'Turn on this rule to update related ticket descriptions and links automatically.'
                          : 'The bot drafts updates in chat and leaves tickets unchanged.'}
                      </Muted>
                    </div>
                  ) : undefined
                }
                on={bot.on.includes(rule.name)}
                onSwitch={(on) =>
                  bot.edit({
                    on: on ? [...bot.on, rule.name] : bot.on.filter((name) => name !== rule.name),
                  })
                }
              />
            ))}
            {!pickView &&
              template.needs.map((need) => (
                <NeedRow key={need.need} need={need} project={bot.project} />
              ))}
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

function RuleRow(props: {
  icon: ReactNode;
  says: string;
  schedule?: ReactNode;
  action?: ReactNode;
  note: string;
  disabled: boolean;
  on: boolean;
  onSwitch: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <li
      className={
        props.action ? 'flex items-start gap-3 px-3 py-2.5' : 'flex items-center gap-3 px-3 py-2.5'
      }
      data-testid="bot-rule"
    >
      <span aria-hidden className="shrink-0 text-muted-foreground [&>svg]:size-4">
        {props.icon}
      </span>
      <div className="min-w-0 flex-1">
        {props.schedule ?? (
          <label htmlFor={id} className="block font-medium text-sm">
            {props.says}
          </label>
        )}
        <label htmlFor={id} className="block">
          <Muted size="xs">{props.note}</Muted>
        </label>
        {props.action}
      </div>
      <Switch
        id={id}
        aria-label={props.schedule ? props.note : props.says}
        disabled={props.disabled}
        checked={props.on}
        onCheckedChange={props.onSwitch}
      />
    </li>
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
