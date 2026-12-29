import type { AutomationRule, BotDetail, ListedAutomation } from '@mesa/core';
import { describeAutomation, monitorSources } from '@mesa/core/browser';
import { CalendarClock, Plus, Zap } from 'lucide-react';
import { useState } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { AutomationRuleDialog } from '@/features/automations/rules/AutomationRuleDialog';
import { MonitorDialog } from '@/features/automations/rules/monitors/MonitorDialog';
import { responses } from '@/features/automations/rules/monitors/sources';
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
  editing,
}: {
  editing?: boolean;
  bot: BotDetail;
  scheduler: Scheduler;
  onChanged: () => Promise<void>;
}) {
  const run = useRun();
  const { act, acting } = useAct();
  const [dialog, edit] = useState<{ kind: 'rule' | 'monitor' | 'timing'; rule?: AutomationRule }>();
  const rules = bot.rules.filter((rule) => !rule.preset);
  return (
    <>
      <FoldGroup
        name="Automations"
        count={rules.length}
        action={
          <Button
            type="button"
            size="xs"
            variant="ghost"
            className="-mr-1.5 text-muted-foreground"
            onClick={() => edit({ kind: 'rule' })}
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
                note={rule.monitor && connections(rule.monitor)}
                edit={
                  editing &&
                  rule.when !== 'asked' && (
                    <div className="mb-2 ml-6 flex flex-wrap gap-2">
                      <Button
                        type="button"
                        variant="outline"
                        size="xs"
                        disabled={acting}
                        onClick={() => edit({ kind: 'rule', rule })}
                      >
                        {rule.monitor ? 'Edit monitor' : 'Edit rule'}
                      </Button>
                      {rule.monitor && (
                        <Button
                          type="button"
                          variant="outline"
                          size="xs"
                          disabled={acting}
                          onClick={() => edit({ kind: 'timing', rule })}
                        >
                          Edit schedule
                        </Button>
                      )}
                    </div>
                  )
                }
                when={
                  monitorStats && !editing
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
                      {!editing && (
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          disabled={acting}
                          onClick={() => edit({ kind: 'rule', rule })}
                        >
                          Edit monitor
                        </Button>
                      )}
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
          onClick={() => edit({ kind: 'monitor' })}
        >
          <Plus aria-hidden /> Add monitor
        </Button>
      </FoldGroup>
      {dialog && dialog.kind !== 'rule' ? (
        <MonitorDialog
          timing={dialog.kind === 'timing'}
          rule={dialog.rule}
          bot={bot.name}
          project={bot.project}
          onClose={() => edit(undefined)}
          onChanged={() => void onChanged()}
        />
      ) : (
        dialog && (
          <AutomationRuleDialog
            bot={bot.name}
            project={bot.project}
            rule={dialog.rule}
            onClose={() => edit(undefined)}
            onChanged={() => void onChanged()}
          />
        )
      )}
    </>
  );
}

function connections(monitor: NonNullable<AutomationRule['monitor']>) {
  const sources = monitorSources(monitor);
  const names = [...new Set(sources.map(({ source }) => source))].join(', ');
  const targets = [
    ...new Set(sources.map(({ server, channel }) => channel || server).filter(Boolean)),
  ];
  const scope = sources.length > 1 ? `${sources.length} sources` : sources[0]?.scope;
  return [names, ...targets, scope, responses[monitor.response]].filter(Boolean).join(' · ');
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
