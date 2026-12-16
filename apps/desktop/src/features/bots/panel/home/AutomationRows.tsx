import type { BotDetail } from '@mesa/core';
import { describeAutomation } from '@mesa/core/browser';
import { Clock, Plus } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { Button } from '@/components/ui/button';
import { AutomationRuleDialog } from '@/features/automations/AutomationRuleDialog';
import { SchedulerAlert } from '@/features/automations/SchedulerAlert';
import { useAct } from '@/lib/useAct';
import { useCommand, useRun } from '@/lib/useCommand';
import { WakeRow } from './WakeRow';

/** The bot's own rules, each a sentence with its switch; Add makes one that asks this bot. */
export function AutomationRows({
  bot,
  onChanged,
}: {
  bot: BotDetail;
  onChanged: () => Promise<void>;
}) {
  const run = useRun();
  const { act, acting } = useAct();
  const scheduler = useCommand('automations.status');
  const [adding, setAdding] = useState(false);
  const rules = bot.rules.filter((rule) => !rule.preset);
  const changed = () => void Promise.all([scheduler.refresh(), onChanged()]);
  return (
    <section aria-label="Automations" className="space-y-1.5">
      <div className="flex items-center justify-between">
        <SectionLabel>Automations</SectionLabel>
        <Button size="xs" variant="ghost" onClick={() => setAdding(true)}>
          <Plus aria-hidden /> Add
        </Button>
      </div>
      {bot.rules.some((rule) => rule.enabled) && (
        <SchedulerAlert scheduler={scheduler.data} onChanged={changed} />
      )}
      {rules.length ? (
        <ul className="divide-y rounded-lg border">
          {rules.map((rule) => (
            <WakeRow
              key={rule.name}
              icon={Clock}
              name={rule.name}
              sentence={describeAutomation(rule)}
              runs={rule}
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
      {adding && (
        <AutomationRuleDialog
          bot={bot.name}
          project={bot.project}
          onClose={() => setAdding(false)}
          onChanged={changed}
        />
      )}
    </section>
  );
}
