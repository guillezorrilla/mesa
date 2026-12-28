import type { AutomationRule, BotDetail, ListedAutomation } from '@mesa/core';
import { describeAutomation } from '@mesa/core/browser';
import { CalendarClock, Plus, Zap } from 'lucide-react';
import { useState } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { AutomationRuleDialog } from '@/features/automations/rules/AutomationRuleDialog';
import { MonitorDialog } from '@/features/automations/rules/monitors/MonitorDialog';
import { RunAutomationButton } from '@/features/automations/rules/RunAutomationButton';
import { startWords } from '@/features/automations/rules/ruleWords';
import type { Scheduler } from '@/features/automations/scheduler/useScheduler';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { WakeRow } from './WakeRow';

/** The bot's own rules, each a sentence with its switch; Add makes one that asks this bot. */
export function AutomationRows({
  bot,
  scheduler,
  onChanged,
}: {
  bot: BotDetail;
  scheduler: Scheduler;
  onChanged: () => Promise<void>;
}) {
  const run = useRun();
  const { act, acting } = useAct();
  const [adding, setAdding] = useState(false);
  const [monitor, edit] = useState<AutomationRule | 'new'>();
  const rules = bot.rules.filter((rule) => !rule.preset);
  return (
    <FoldGroup
      name="Automations"
      action={
        <Button
          type="button"
          size="xs"
          variant="ghost"
          className="-mr-1.5 text-muted-foreground"
          onClick={() => setAdding(true)}
        >
          <Plus aria-hidden /> Add
        </Button>
      }
    >
      {rules.length ? (
        <ul>
          {rules.map(({ next, last, weeklyCost, monitorStats, ...rule }) => (
            <WakeRow
              key={rule.name}
              icon={rule.when === 'cron' || rule.changes ? CalendarClock : Zap}
              name={rule.name}
              when={
                monitorStats
                  ? [
                      startWords(rule),
                      monitorStats.sources.some((s) => s.result === 'unavailable')
                        ? 'Unavailable'
                        : monitorStats.method === 'status'
                          ? 'Status first'
                          : `Up to ${monitorStats.maxTurnsPerDay} turns/day`,
                    ].join(' · ')
                  : startWords(rule)
              }
              scheduler={scheduler}
              sentence={describeAutomation(rule)}
              runs={{ next, last, weeklyCost }}
              control={
                rule.monitor && (
                  <div className="flex flex-wrap gap-2">
                    {monitorStats && <MonitorResults stats={monitorStats} />}
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={acting}
                      onClick={() => edit(rule)}
                    >
                      Edit monitor
                    </Button>
                    <RunAutomationButton
                      rule={rule}
                      disabled={acting}
                      onChanged={() => void onChanged()}
                    />
                  </div>
                )
              }
              on={rule.enabled}
              disabled={acting}
              onSwitch={(on) =>
                void act(async () => {
                  if (
                    await run(on ? 'automations.enable' : 'automations.disable', {
                      name: rule.name,
                    })
                  )
                    await onChanged();
                  return undefined;
                })
              }
            />
          ))}
        </ul>
      ) : (
        <Muted size="xs">Nothing yet: a rule asks it something on a schedule or an event.</Muted>
      )}
      <Button
        type="button"
        size="sm"
        variant="outline"
        className="mt-2"
        onClick={() => edit('new')}
      >
        <Plus aria-hidden /> Add monitor
      </Button>
      {monitor && (
        <MonitorDialog
          bot={bot.name}
          project={bot.project}
          rule={monitor === 'new' ? undefined : monitor}
          onClose={() => edit(undefined)}
          onChanged={() => void onChanged()}
        />
      )}
      {adding && (
        <AutomationRuleDialog
          bot={bot.name}
          project={bot.project}
          onClose={() => setAdding(false)}
          onChanged={() => void onChanged()}
        />
      )}
    </FoldGroup>
  );
}

function MonitorResults({ stats }: { stats: NonNullable<ListedAutomation['monitorStats']> }) {
  return (
    <div className="w-full space-y-1">
      <p>
        {stats.method === 'status'
          ? 'Status first'
          : stats.method === 'mixed'
            ? 'Status and agent'
            : 'Agent every check'}{' '}
        · Up to {stats.maxTurnsPerDay} agent turns per scheduled day
      </p>
      <p>
        {stats.lastCheck
          ? `Last check ${new Date(stats.lastCheck).toLocaleString()} · ${stats.reason}`
          : 'No checks yet'}
      </p>
      <p>
        {stats.sourceChecks} status checks · {stats.skippedCalls} agent calls skipped ·{' '}
        {stats.dispatchedTurns} turns dispatched · {stats.unavailableChecks} unavailable ·{' '}
        {stats.manualTurns} manual turns
      </p>
      {stats.sources.map((s) => (
        <div key={s.account ?? `${s.source}-${s.scope}`} className="break-words">
          {s.source} {s.scope} ·{' '}
          {s.method === 'agent'
            ? 'Agent'
            : `Status · ${s.result ? `${s.result} (${s.reason})` : 'Not checked'}`}
          {s.account && (
            <details>
              <summary>Credential account</summary>
              <code className="break-all">{s.account}</code>
            </details>
          )}
        </div>
      ))}
    </div>
  );
}
