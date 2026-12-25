import type { BotSuggestion } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { BookOpen, Check, Clock, History, Pencil, Zap } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import { Muted } from '@/components/text/Muted';
import { AS_TYPED } from '@/components/ui/asTyped';
import { Button } from '@/components/ui/button';
import { Switch } from '@/components/ui/switch';
import { AdvisesField } from '../advisor/AdvisesField';
import { AvatarButton } from '../avatar/AvatarPicker';
import type { Bots } from '../useBots';
import { longDay } from '../when';
import { GoalField } from './GoalField';
import { ConnectNeed, NeedRow } from './NeedRow';
import type { NewBot, Start } from './useNewBot';

/** The template whose bot advises projects by itself. */
export const ADVISOR = 'advisor';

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
  const { template, suggestion } = start;
  const missing = template.needs.filter((need) => !need.ready);
  const timed = template.rules.some(({ checkIn, when }) => !checkIn && when === 'cron');
  return (
    <div className="space-y-6" data-testid="new-bot-template">
      <div className="flex items-start gap-5">
        <AvatarButton avatar={bot.avatar} size={64} onPick={(avatar) => bot.edit({ avatar })} />
        <div className="min-w-0 flex-1 space-y-1.5 pt-1">
          <div className="flex w-fit max-w-full items-center gap-2 border-b border-dashed border-muted-foreground/50 focus-within:border-ring focus-within:border-solid">
            <input
              {...AS_TYPED}
              id="new-bot-name"
              aria-label="Name"
              aria-invalid={!!bot.wrong}
              aria-describedby="new-bot-name-note"
              className="field-sizing-content min-w-24 max-w-full bg-transparent pb-1 font-semibold text-xl outline-none"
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
      {missing.length > 0 && (
        <div
          data-testid="new-bot-missing"
          className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-md border border-state-waiting/50 bg-state-waiting/10 px-3 py-2 text-sm"
        >
          <p role="status" className="min-w-48 flex-1">
            {bot.later
              ? `${template.name} ${timed ? 'has nothing to read until this is connected; switch its work on then' : 'starts its work once this is connected'}: `
              : `${template.name} cannot work here yet. Not connected: `}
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
      <GoalField rows={1} goal={bot.goal} onGoal={(goal) => bot.edit({ goal })} />
      {template.id === ADVISOR && (
        <section aria-label="Advises" className="flex items-start justify-between gap-4">
          <div className="space-y-0.5">
            <label htmlFor="new-bot-advises" className="font-semibold text-sm">
              Advises
            </label>
            <Muted size="xs">A project with its own advisor keeps it.</Muted>
          </div>
          <AdvisesField
            id="new-bot-advises"
            value={bot.advises}
            project={bot.project === GENERAL_PROJECT ? undefined : bot.project}
            projects={props.projects}
            onChange={(advises) => bot.edit({ advises })}
          />
        </section>
      )}
      <section aria-label="What it does" className="space-y-2.5">
        <h3 className="font-semibold text-sm">What it does</h3>
        <ul className="space-y-2">
          {template.does.map((line) => (
            <li key={line} className="flex gap-2.5 text-sm">
              <Check aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" /> {line}
            </li>
          ))}
        </ul>
      </section>
      <section aria-label="Comes with" className="space-y-2.5">
        <div className="flex items-baseline justify-between gap-4">
          <h3 className="font-semibold text-sm">Comes with</h3>
          {template.rules.length > 0 && (
            <Muted size="xs">What is on runs by itself, on your plan</Muted>
          )}
        </div>
        <ul className="divide-y rounded-md border">
          {template.rules.map((rule) => (
            <RuleRow
              key={rule.name}
              icon={rule.when === 'cron' ? <Clock /> : <Zap />}
              says={rule.says}
              note={rule.note}
              on={bot.on.includes(rule.name)}
              onSwitch={(on) =>
                bot.edit({
                  on: on ? [...bot.on, rule.name] : bot.on.filter((name) => name !== rule.name),
                })
              }
            />
          ))}
          {template.needs.map((need) => (
            <NeedRow key={need.need} need={need} project={bot.project} />
          ))}
          {template.skills.map((skill) => (
            <li key={skill} className="flex items-center gap-3 px-3 py-2.5 text-sm">
              <BookOpen aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              <span className="min-w-0 flex-1 font-medium">{skill}</span>
              <Muted size="xs">Skill, included</Muted>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}

function RuleRow(props: {
  icon: ReactNode;
  says: string;
  note: string;
  on: boolean;
  onSwitch: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <li className="flex items-center gap-3 px-3 py-2.5" data-testid="bot-rule">
      <span aria-hidden className="shrink-0 text-muted-foreground [&>svg]:size-4">
        {props.icon}
      </span>
      <label htmlFor={id} className="min-w-0 flex-1">
        <span className="block font-medium text-sm">{props.says}</span>
        <Muted size="xs">{props.note}</Muted>
      </label>
      <Switch id={id} checked={props.on} onCheckedChange={props.onSwitch} />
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
