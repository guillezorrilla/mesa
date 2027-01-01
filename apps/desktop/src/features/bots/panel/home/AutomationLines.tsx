import type { BotDetail } from '@mesa/core';
import { CalendarClock, Clock, GitPullRequest, Plus, Zap } from 'lucide-react';
import { startWords } from '@/features/automations/rules/ruleWords';
import { useNow } from '@/lib/time/useNow';
import { ruleName, wakes } from '../runWords';
import { waitWords } from '../schedule/waitWords';
import { HomeRow, RowValue } from './HomeRow';

/** What the bot does by itself, a line for each rule and each wait; each opens its Schedule. */
export function AutomationLines({ bot, onSchedule }: { bot: BotDetail; onSchedule: () => void }) {
  const now = useNow();
  const on = wakes(bot);
  // Its own rules show when they are off too, as a person put them there.
  const rules = bot.rules.filter((rule) => !rule.preset || on.includes(rule));
  return (
    <ul>
      {rules.map((rule) => {
        const Icon = rule.when === 'cron' || rule.changes ? CalendarClock : Zap;
        return (
          <li key={rule.name}>
            <HomeRow
              mark={<Icon aria-hidden className="text-muted-foreground" />}
              title={ruleName(rule)}
              quiet={!on.includes(rule)}
              onClick={onSchedule}
            >
              <RowValue>{on.includes(rule) ? startWords(rule) : 'Off'}</RowValue>
            </HomeRow>
          </li>
        );
      })}
      {bot.waits.map((wait) => {
        const Icon = wait.url ? GitPullRequest : Clock;
        return (
          <li key={wait.id}>
            <HomeRow
              mark={<Icon aria-hidden className="text-muted-foreground" />}
              title={wait.note}
              note={waitWords(wait, now, !!bot.paused)}
              onClick={onSchedule}
            />
          </li>
        );
      })}
      {!rules.length && (
        <li>
          <HomeRow
            mark={<Plus aria-hidden className="text-muted-foreground" />}
            title="Add an automation"
            quiet
            onClick={onSchedule}
          />
        </li>
      )}
    </ul>
  );
}
