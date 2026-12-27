import type { AutomationRule } from '@mesa/core';
import { describeAutomation } from '@mesa/core/browser';
import { CalendarClock, Plus } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { PageHeader } from '@/components/layout/PageHeader';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryAlert } from '@/components/status/RetryAlert';
import { WorkingState } from '@/components/status/WorkingState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { BotMark } from '@/features/bots/avatar/BotMark';
import { useBotsContext } from '@/features/bots/useBots';
import { stamp } from '@/features/bots/when';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { heldBy, runMark } from '../runs/runWords';
import { BackgroundRuns } from '../scheduler/BackgroundRuns';
import { SchedulerOffer, SchedulerStep } from '../scheduler/SchedulerStep';
import type { Automations } from '../useAutomations';
import { AutomationRuleDialog } from './AutomationRuleDialog';
import { RuleWorkspace } from './RuleWorkspace';
import { RunAutomationButton } from './RunAutomationButton';
import { ADVISED_PROJECTS, sameRule } from './ruleRows';

/** Share rule actions and dialogs between Project Settings and the filterable workspace. */
export function AutomationRulesPanel(props: {
  automations: Automations;
  project?: string;
  workspace?: { onProject: (project: string) => void };
}) {
  const now = useNow();
  const bots = useBotsContext();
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
  const toggle = (rule: AutomationRule) => {
    if (rule.enabled) change('automations.disable', rule.name);
    else if (scheduler.missing) setOffered(rule.name);
    else change('automations.enable', rule.name);
  };
  const offer = (name: string) =>
    offered === name && scheduler.missing ? (
      <SchedulerOffer
        scheduler={scheduler}
        onInstalled={() => {
          setOffered(undefined);
          change('automations.enable', name);
        }}
        onDecline={() => setOffered(undefined)}
      />
    ) : null;
  const runs = scheduler.data?.runs.filter(
    (r) => !props.project || r.rule.project === props.project,
  );
  const shown = rules.data?.filter(
    (rule) =>
      !props.project ||
      rule.project === props.project ||
      (rule.project === ADVISED_PROJECTS && runs?.some((r) => sameRule(rule, r.rule))),
  );
  const empty = shown?.length === 0 && (!props.workspace || !runs?.length);
  const lastRun = (rule: AutomationRule) => runs?.filter((r) => sameRule(rule, r.rule)).at(-1);
  const add = (
    <Button onClick={() => setAdding(true)}>{props.workspace && <Plus />}Add automation</Button>
  );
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
      {props.workspace && (
        <PageHeader title="Automations">
          <div className="flex flex-wrap gap-2">
            <BackgroundRuns {...props.automations} />
            {!empty && add}
          </div>
        </PageHeader>
      )}
      <SchedulerStep scheduler={scheduler} />
      {!props.workspace && !empty && add}
      {failed.map((each) => each && <RetryAlert key={each.title} {...each} onRetry={refresh} />)}
      {!rules.error && !rules.data && (
        <div className="grid min-h-60">
          <WorkingState>Reading your automations</WorkingState>
        </div>
      )}
      {empty && (
        <div className="grid min-h-60 rounded-lg border">
          <CenteredState
            icon={CalendarClock}
            title="No automations yet"
            message="A rule starts a session, or types into one, at a time or when something happens."
            action={add}
          />
        </div>
      )}
      {props.workspace ? (
        <RuleWorkspace
          key={props.project}
          project={props.project ?? ''}
          onProject={props.workspace.onProject}
          names={[
            ...(rules.data ?? []).map((r) => r.project).filter((p) => p !== ADVISED_PROJECTS),
            ...(scheduler.data?.runs ?? []).map((r) => r.rule.project),
          ]}
          onChanged={refresh}
          rules={shown ?? []}
          runs={runs}
          acting={acting}
          onEdit={setEditing}
          onRemove={setRemove}
          onToggle={toggle}
          offer={offer}
          onAction={(action, id) =>
            void act(async () => {
              if (
                await run(action === 'approve' ? 'automations.approve' : 'automations.cancel', {
                  id,
                })
              )
                refresh();
              return undefined;
            })
          }
        />
      ) : (
        shown?.map((rule) => {
          const last = lastRun(rule);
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
                      Last run {runMark(last, bots).label.toLowerCase()},{' '}
                      {stamp(last.endedAt ?? last.trigger.at, now)}
                      {last.reason && !heldBy(last, bots) ? `: ${last.reason}` : ''}
                    </Muted>
                  )}
                  <div className="relative">{offer(rule.name)}</div>
                </div>
                {!rule.preset && (
                  <div className="relative flex gap-2">
                    <RunAutomationButton
                      key={JSON.stringify(rule)}
                      rule={rule}
                      disabled={acting}
                      onChanged={refresh}
                    />
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={acting}
                      aria-label={`${rule.enabled ? 'Disable' : 'Enable'} ${rule.name}`}
                      onClick={() => toggle(rule)}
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
                )}
              </CardContent>
            </Card>
          );
        })
      )}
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
