import type { BotTemplate } from '@mesa/core';
import { monitorSources } from '@mesa/core/browser';
import { Clock, Zap } from 'lucide-react';
import { useId } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { Switch } from '@/components/ui/switch';
import { turnEstimate } from '@/features/automations/rules/monitors/sources';
import { SchedulePicker } from '@/features/automations/rules/SchedulePicker';
import { cn } from '@/lib/utils';
import type { NewBot } from './useNewBot';

type Rule = BotTemplate['rules'][number];

export function TemplateRuleRow({
  bot,
  rule,
  selectedView,
}: {
  bot: NewBot;
  rule: Rule;
  selectedView: boolean;
}) {
  const id = useId();
  const { name, when } = rule;
  const schedule = bot.suggestion ? undefined : rule.schedule;
  const on = bot.on.includes(name);
  const disabled = bot.blocked(rule);
  const ticketUpdates =
    bot.template?.id === 'ticket-triage' && name === 'related-changes' && !bot.suggestion;
  const Icon = when === 'cron' || rule.schedule || rule.optional ? Clock : Zap;
  const says =
    selectedView && when === 'ticket' && !rule.optional
      ? 'When a new ticket appears in the selected view'
      : rule.says;
  const note = rule.checkIn && schedule ? 'Looks at its goals and writes to you' : rule.note;
  return (
    <li
      className={cn('flex gap-3 px-3 py-2.5', ticketUpdates ? 'items-start' : 'items-center')}
      data-testid="bot-rule"
    >
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1">
        {schedule ? (
          <SchedulePicker
            initial={schedule}
            value={bot.schedules[name] ?? schedule}
            disabled={disabled}
            suffix={when === 'ticket' ? ' if tickets changed' : undefined}
            onChange={(cron) => bot.edit({ schedules: { ...bot.schedules, [name]: cron } })}
          />
        ) : (
          <label htmlFor={id} className="block font-medium text-sm">
            {says}
          </label>
        )}
        <label htmlFor={id} className="block">
          <Muted size="xs">{note}</Muted>
        </label>
        {rule.optional && when === 'cron' && (
          <Muted size="xs">Schedule shows what it costs a week once it has run.</Muted>
        )}
        {rule.monitor && schedule && (
          <Muted size="xs">
            {turnEstimate(
              bot.monitor ? bot.sources : monitorSources(rule.monitor),
              bot.schedules[name] ?? schedule,
            )}
          </Muted>
        )}
        {ticketUpdates && (
          <TicketUpdateField
            on={on}
            update={bot.updateTickets}
            onChange={(updateTickets) => bot.edit({ updateTickets })}
          />
        )}
      </div>
      <Switch
        id={id}
        aria-label={schedule ? note : says}
        disabled={disabled}
        checked={on}
        onCheckedChange={(enabled) =>
          bot.edit({
            on: enabled ? [...bot.on, name] : bot.on.filter((current) => current !== name),
          })
        }
      />
    </li>
  );
}

function TicketUpdateField(props: {
  on: boolean;
  update: boolean;
  onChange: (value: boolean) => void;
}) {
  const automatic = props.on
    ? 'Automatically edits only related ticket descriptions and links.'
    : 'Turn on this rule to update related ticket descriptions and links automatically.';
  return (
    <div className="mt-2 space-y-1.5">
      <SegmentedControl
        label="Related ticket updates"
        className="w-fit"
        options={[
          ['suggest', 'Suggest in chat'],
          ['update', 'Update tickets'],
        ]}
        value={props.update ? 'update' : 'suggest'}
        onChange={(mode) => props.onChange(mode === 'update')}
      />
      <Muted size="xs">
        {props.update ? automatic : 'The bot drafts updates in chat and leaves tickets unchanged.'}
      </Muted>
    </div>
  );
}
