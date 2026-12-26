import type { AutomationRule } from '@mesa/core';
import { describeAutomation, projectLabel } from '@mesa/core/browser';
import { CalendarClock } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryAlert } from '@/components/status/RetryAlert';
import { WorkingState } from '@/components/status/WorkingState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { BotMark } from '@/features/bots/avatar/BotMark';
import { stamp } from '@/features/bots/when';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { RUN_MARKS } from '../runs/runWords';
import { SchedulerOffer, SchedulerStep } from '../scheduler/SchedulerStep';
import type { Automations } from '../useAutomations';
import { AutomationRuleDialog } from './AutomationRuleDialog';

/**
 * The profile's rules, or one project's when `project` is given, each as a sentence with its last
 * run, a toggle and removal; the scheduler's step shows while they cannot run.
 */
export function AutomationRulesPanel(props: { automations: Automations; project?: string }) {
  const now = useNow();
  const { rules, scheduler, refresh } = props.automations;
  const run = useRun();
  const { act, acting } = useAct();
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<AutomationRule>();
  const [remove, setRemove] = useState<string>();
  /** The rule switched on while there is no scheduler to run it. */
  const [offered, setOffered] = useState<string>();
  const change = (command: 'automations.enable' | 'automations.disable', name: string) =>
    void act(async () => {
      if (await run(command, { name })) refresh();
      return undefined;
    });
  const shown = rules.data?.filter((rule) => !props.project || rule.project === props.project);
  const lastRun = (name: string, project: string) =>
    scheduler.data?.runs.filter((r) => r.rule.name === name && r.rule.project === project).at(-1);
  const add = <Button onClick={() => setAdding(true)}>Add automation</Button>;
  // One cause is said once, over whichever could not be read.
  const failed = [
    rules.error && { title: 'The automations could not be read', message: rules.error.message },
    scheduler.error && {
      title: "The scheduler's state could not be read",
      message: scheduler.error.message,
    },
  ].filter((each, i, all) => each && all.findIndex((one) => one?.message === each.message) === i);
  return (
    <section aria-label="Automation rules" className="space-y-3">
      <SchedulerStep scheduler={scheduler} />
      {shown?.length !== 0 && add}
      {failed.map((each) => each && <RetryAlert key={each.title} {...each} onRetry={refresh} />)}
      {!rules.error && !rules.data && (
        <div className="grid min-h-60">
          <WorkingState>Reading your automations</WorkingState>
        </div>
      )}
      {shown?.length === 0 && (
        <div className="grid min-h-60 rounded-lg border">
          <CenteredState
            icon={CalendarClock}
            title="No automations yet"
            message="A rule starts a session, or types into one, at a time or when something happens."
            action={add}
          />
        </div>
      )}
      {shown?.map((rule) => {
        const last = lastRun(rule.name, rule.project);
        return (
          <Card
            key={rule.name}
            className={cn(
              'relative rounded-lg py-0 shadow-none',
              !rule.preset && 'hover:bg-accent/60',
            )}
          >
            <CardContent className="flex items-center justify-between gap-3 py-3">
              <div className="min-w-0">
                <p className="flex items-center gap-2 font-medium">
                  <BotMark session={rule.session} />
                  {rule.preset ? (
                    // A preset is its bot's, changed in the bot's Schedule tab.
                    rule.name
                  ) : (
                    // Its click area is the whole row; the row's own buttons sit above it.
                    <button
                      type="button"
                      disabled={acting}
                      aria-label={`Edit ${rule.name}`}
                      className="text-left outline-none after:absolute after:inset-0 after:rounded-lg focus-visible:after:outline-2 focus-visible:after:outline-ring"
                      onClick={() => setEditing(rule)}
                    >
                      {rule.name}
                    </button>
                  )}
                  {!props.project && (
                    <span className="font-normal text-muted-foreground">
                      {' '}
                      · {projectLabel(rule.project)}
                    </span>
                  )}
                  {!rule.enabled && (
                    <span className="font-normal text-muted-foreground"> · disabled</span>
                  )}
                  {rule.enabled && scheduler.missing && (
                    <span className="font-normal text-muted-foreground">
                      {' '}
                      · {scheduler.missing}
                    </span>
                  )}
                </p>
                <p className="text-muted-foreground text-sm">{describeAutomation(rule)}</p>
                {last && (
                  <Muted size="xs">
                    Last run {RUN_MARKS[last.status].label.toLowerCase()},{' '}
                    {stamp(last.endedAt ?? last.trigger.at, now)}
                    {last.reason ? `: ${last.reason}` : ''}
                  </Muted>
                )}
                {offered === rule.name && scheduler.missing && (
                  <div className="relative">
                    <SchedulerOffer
                      scheduler={scheduler}
                      onInstalled={() => {
                        setOffered(undefined);
                        change('automations.enable', rule.name);
                      }}
                      onDecline={() => setOffered(undefined)}
                    />
                  </div>
                )}
              </div>
              <div className="relative flex gap-2">
                <Button
                  size="sm"
                  variant="outline"
                  disabled={acting}
                  aria-label={`${rule.enabled ? 'Disable' : 'Enable'} ${rule.name}`}
                  onClick={() => {
                    if (rule.enabled) change('automations.disable', rule.name);
                    else if (scheduler.missing) setOffered(rule.name);
                    else change('automations.enable', rule.name);
                  }}
                >
                  {rule.enabled ? 'Disable' : 'Enable'}
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={acting}
                  onClick={() => setRemove(rule.name)}
                >
                  Remove
                </Button>
              </div>
            </CardContent>
          </Card>
        );
      })}
      {adding && (
        <AutomationRuleDialog
          project={props.project}
          onClose={() => setAdding(false)}
          onChanged={refresh}
        />
      )}
      {editing && (
        <AutomationRuleDialog
          rule={editing}
          bot={editing.bot}
          onClose={() => setEditing(undefined)}
          onChanged={refresh}
        />
      )}
      {remove && (
        <ActionDialog
          testId="automation-remove-dialog"
          title={`Remove ${remove}?`}
          description="This rule will be removed from this profile."
          submit={{
            label: 'Remove rule',
            testId: 'automation-remove',
            disabled: acting,
            variant: 'destructive',
          }}
          onCancel={() => setRemove(undefined)}
          onSubmit={() =>
            void act(async () => {
              if (await run('automations.remove', { name: remove })) {
                setRemove(undefined);
                refresh();
              }
              return undefined;
            })
          }
        >
          <p>{remove}</p>
        </ActionDialog>
      )}
    </section>
  );
}
