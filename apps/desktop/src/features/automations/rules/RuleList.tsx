import { projectLabel } from '@mesa/core/browser';
import { Bot, Clock } from 'lucide-react';
import type { ReactNode } from 'react';
import { Switch } from '@/components/ui/switch';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import { stamp } from '@/features/bots/when';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { attentionRun, runMark } from '../runs/runWords';
import type { RuleRow } from './ruleRows';
import { startWords } from './ruleWords';
import { TRIGGERS } from './triggers';

const columns =
  'grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 @lg/list:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_9rem]';
export function RuleList(props: {
  rows: RuleRow[];
  selected?: string;
  onPick: (key: string) => void;
  acting: boolean;
  onToggle: (rule: RuleRow['rule']) => void;
  offer: (name: string) => ReactNode;
  known: boolean;
}) {
  const bots = useBotsContext();
  const now = useNow();
  const groups = [
    ['Your rules', props.rows.filter((r) => !r.archived && !r.rule.bot)],
    ['Bot rules', props.rows.filter((r) => !r.archived && r.rule.bot)],
    ['Past rules', props.rows.filter((r) => r.archived)],
  ] as const;
  return (
    <div className="@container/list overflow-clip rounded-lg border bg-card">
      {groups.map(
        ([title, rows]) =>
          rows.length > 0 && (
            <section key={title} aria-label={title}>
              <div className="flex items-center gap-3 bg-panel px-4 py-2 text-xs text-muted-foreground">
                <div className={cn(columns, 'flex-1')}>
                  <h3 className="font-medium text-foreground text-sm">{title}</h3>
                  <span className="hidden @lg/list:block">When</span>
                  <span className="hidden @lg/list:block">Last run</span>
                </div>
                <span className="w-11 text-center">{rows[0]?.archived ? '' : 'On'}</span>
              </div>
              {rows.map(({ key, rule, runs, archived }) => {
                const last = runs.at(-1);
                const attention = attentionRun(runs, bots);
                const mark = last && runMark(last, bots);
                const Icon = TRIGGERS.find(([when]) => when === rule.when)?.[2] ?? Bot;
                const Status = mark?.icon ?? Clock;
                return (
                  <div key={key} className="border-t">
                    <div
                      className={cn(
                        'flex items-center gap-3 pr-4 hover:bg-panel',
                        key === props.selected &&
                          '@4xl/workspace:bg-picked/55 @4xl/workspace:shadow-[inset_3px_0_var(--foreground)] @4xl/workspace:hover:bg-picked/60',
                      )}
                    >
                      <button
                        type="button"
                        aria-label={`View ${rule.name}`}
                        aria-pressed={key === props.selected}
                        className={cn(
                          columns,
                          'min-w-0 flex-1 gap-y-1 py-3 pl-4 text-left text-sm wrap-anywhere outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring',
                        )}
                        onClick={() => props.onPick(key)}
                      >
                        <span className="col-span-2 flex items-center gap-3 @lg/list:col-span-1">
                          <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                          <span>
                            <span className="font-medium">{rule.name}</span>
                            <span className="block text-muted-foreground text-xs">
                              {projectLabel(rule.project)}
                              {rule.bot && ` / ${botLabel(rule.bot)}`}
                              {!archived && !rule.enabled && ' / Off'}
                            </span>
                          </span>
                        </span>
                        <span className="col-span-2 pl-7 text-muted-foreground @lg/list:col-span-1 @lg/list:pl-0">
                          {startWords(rule)}
                        </span>
                        <span className="col-span-2 flex flex-wrap items-center gap-x-2 pl-7 text-xs @lg/list:col-span-1 @lg/list:block @lg/list:pl-0">
                          <span
                            className={cn(
                              'flex items-center gap-1 font-medium',
                              mark?.ink ?? 'text-muted-foreground',
                            )}
                          >
                            <Status aria-hidden className="size-3.5" />
                            {mark?.label ?? (props.known ? 'No runs' : 'Unknown')}
                          </span>
                          {attention && attention !== last && (
                            <span className="block font-medium text-state-waiting">
                              {runMark(attention, bots).label}
                            </span>
                          )}
                          {last && (
                            <span className="text-muted-foreground">
                              {stamp(last.endedAt ?? last.trigger.at, now)}
                            </span>
                          )}
                        </span>
                      </button>
                      {archived || rule.preset ? (
                        <span className="w-11 shrink-0" />
                      ) : (
                        <Switch
                          checked={rule.enabled}
                          disabled={props.acting}
                          aria-label={`${rule.enabled ? 'Disable' : 'Enable'} ${rule.name}`}
                          onCheckedChange={() => props.onToggle(rule)}
                        />
                      )}
                    </div>
                    {!archived && props.offer(rule.name)}
                  </div>
                );
              })}
            </section>
          ),
      )}
    </div>
  );
}
