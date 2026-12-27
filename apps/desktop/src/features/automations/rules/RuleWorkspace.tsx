import type { AutomationRule, AutomationRun } from '@mesa/core';
import { describeAutomation } from '@mesa/core/browser';
import { ArrowLeft, Bot, Pencil, Trash2 } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { CountPill } from '@/components/figures/CountPill';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { botLabel } from '@/features/bots/botName';
import { BotScheduleDialog } from '@/features/bots/panel/schedule/BotScheduleDialog';
import { useBotsContext } from '@/features/bots/useBots';
import { ProjectFilterField } from '@/features/projects/filter/ProjectFilterField';
import { cn } from '@/lib/utils';
import { AutomationRunsPanel } from '../runs/AutomationRunsPanel';
import { attentionRun } from '../runs/runWords';
import { RuleList } from './RuleList';
import { RunAutomationButton } from './RunAutomationButton';
import { ruleRows } from './ruleRows';

type Props = Pick<ComponentProps<typeof RuleList>, 'acting' | 'onToggle' | 'offer'> & {
  onChanged: () => void;
  names: string[];
  project: string;
  onProject: (project: string) => void;
  rules: AutomationRule[];
  runs?: AutomationRun[];
  onEdit: (rule: AutomationRule) => void;
  onRemove: (name: string) => void;
  onAction: ComponentProps<typeof AutomationRunsPanel>['onAction'];
};

export function RuleWorkspace(props: Props) {
  const bots = useBotsContext();
  const [schedule, setSchedule] = useState<string>();
  const opened = bots?.named(schedule);
  const [picked, pick] = useState<string>();
  const [tab, setTab] = useState<'All' | 'Needs you' | 'Off'>('All');
  const all = ruleRows(props.rules, props.runs ?? []);
  const tabs = {
    All: all,
    'Needs you': all.filter((r) => attentionRun(r.runs, bots)),
    Off: all.filter((r) => !r.archived && !r.rule.enabled),
  };
  const rows = tabs[tab];
  const selected = rows.find((r) => r.key === picked);
  const active = selected ?? rows[0];
  const rule = active?.rule;
  const bot = bots?.named(rule?.bot);
  return (
    <>
      {opened && (
        <BotScheduleDialog
          bot={opened}
          onChanged={props.onChanged}
          onClose={() => setSchedule(undefined)}
        />
      )}
      <div
        className={cn(
          'flex flex-wrap-reverse items-end justify-between gap-x-3 border-b',
          selected && 'hidden @4xl/workspace:flex',
        )}
      >
        <TabLine
          label="Automation filters"
          className="gap-3 @md/workspace:gap-6"
          value={tab}
          onChange={(value) => {
            setTab(value);
            pick(undefined);
          }}
          tabs={(['All', 'Needs you', 'Off'] as const).map(
            (name) =>
              [
                name,
                <span key={name}>
                  {name}{' '}
                  <CountPill
                    count={tabs[name].length}
                    className={
                      name === 'Needs you' && tabs[name].length
                        ? ''
                        : 'bg-muted text-muted-foreground'
                    }
                  />
                </span>,
              ] as const,
          )}
        />
        <div className="mb-2 w-44 max-w-full">
          <ProjectFilterField
            id="automations-project"
            names={props.names}
            value={props.project}
            onChange={props.onProject}
          />
        </div>
      </div>
      {active && rule ? (
        <div className="grid items-start gap-5 @4xl/workspace:grid-cols-[minmax(0,1.9fr)_minmax(20rem,1fr)]">
          <div className={cn('min-w-0', selected && 'hidden @4xl/workspace:block')}>
            <RuleList
              rows={rows}
              known={!!props.runs}
              selected={active.key}
              onPick={pick}
              acting={props.acting}
              onToggle={props.onToggle}
              offer={props.offer}
            />
          </div>
          <section
            aria-label="Automation details"
            className={cn(
              'min-w-0 space-y-3 rounded-lg border bg-card p-4 wrap-anywhere @4xl/workspace:sticky @4xl/workspace:top-0 @4xl/workspace:block',
              !selected && 'hidden',
            )}
          >
            <Button
              size="sm"
              variant="ghost"
              className="@4xl/workspace:hidden"
              onClick={() => pick(undefined)}
            >
              <ArrowLeft />
              All rules
            </Button>
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="mr-auto font-semibold text-lg">{rule.name}</h3>
              {!active.archived && (
                <RunAutomationButton
                  key={JSON.stringify(rule)}
                  rule={rule}
                  disabled={props.acting}
                  onChanged={props.onChanged}
                />
              )}
              {!active.archived && !rule.preset && (
                <>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={props.acting}
                    aria-label={`Edit ${rule.name}`}
                    onClick={() => props.onEdit(rule)}
                  >
                    <Pencil />
                    Edit
                  </Button>
                  <IconButton
                    label="Remove"
                    icon={Trash2}
                    disabled={props.acting}
                    onClick={() => props.onRemove(rule.name)}
                  />
                </>
              )}
            </div>
            <p className="text-sm text-muted-foreground">{describeAutomation(rule)}</p>
            {(rule.goal || rule.prompt) && (
              <p className="border-l-2 pl-3 text-sm whitespace-pre-wrap">
                {rule.goal || rule.prompt}
              </p>
            )}
            {bot && (
              <Button
                size="sm"
                variant="link"
                className="px-0"
                onClick={() => setSchedule(bot.name)}
              >
                <Bot />
                Open {botLabel(bot.name)}'s schedule
              </Button>
            )}
            {props.runs && (
              <AutomationRunsPanel
                onChanged={props.onChanged}
                runs={active.runs}
                acting={props.acting}
                onAction={props.onAction}
              />
            )}
          </section>
        </div>
      ) : (
        all.length > 0 && (
          <div className="grid min-h-48">
            <CenteredState
              title="No matching rules"
              message="Try a different filter."
              action={
                <Button variant="outline" onClick={() => setTab('All')}>
                  Show all rules
                </Button>
              }
            />
          </div>
        )
      )}
    </>
  );
}
