import type { BotDetail } from '@mesa/core';
import { describeAutomation } from '@mesa/core/browser';
import { CalendarClock, Plus, Zap } from 'lucide-react';
import { useState } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { AutomationRuleDialog } from '@/features/automations/rules/AutomationRuleDialog';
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
          {rules.map((rule) => (
            <WakeRow
              key={rule.name}
              icon={rule.when === 'cron' || rule.changes ? CalendarClock : Zap}
              name={rule.name}
              when={startWords(rule)}
              scheduler={scheduler}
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
          onChanged={() => void onChanged()}
        />
      )}
    </FoldGroup>
  );
}
