import { describeAutomation, projectLabel } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { BotMark } from '@/features/bots/avatar/BotMark';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { AutomationRuleDialog } from './AutomationRuleDialog';
import { SchedulerOffer, SchedulerStep } from './SchedulerStep';
import type { Automations } from './useAutomations';

/**
 * The profile's rules, or one project's when `project` is given, each as a sentence with its last
 * run, a toggle and removal; the scheduler's step shows while they cannot run.
 */
export function AutomationRulesPanel(props: { automations: Automations; project?: string }) {
  const { rules, scheduler, refresh } = props.automations;
  const run = useRun();
  const { act, acting } = useAct();
  const [adding, setAdding] = useState(false);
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
  return (
    <section aria-label="Automation rules" className="space-y-3">
      <SchedulerStep scheduler={scheduler} />
      <Button onClick={() => setAdding(true)}>Add automation</Button>
      {rules.error && (
        <p role="alert" className="text-destructive">
          {rules.error.message}
        </p>
      )}
      {rules.busy && !rules.data && <Muted>Loading automations...</Muted>}
      {shown?.length === 0 && <Muted>No automations defined.</Muted>}
      {shown?.map((rule) => {
        const last = lastRun(rule.name, rule.project);
        return (
          <Card key={rule.name}>
            <CardContent className="flex items-center justify-between gap-3 py-3">
              <div className="min-w-0">
                <p className="flex items-center gap-2 font-medium">
                  <BotMark session={rule.session} />
                  {rule.name}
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
                <p className="text-sm">{describeAutomation(rule)}</p>
                {last && (
                  <Muted size="xs">
                    Last run {last.status},{' '}
                    {new Date(last.endedAt ?? last.trigger.at).toLocaleString()}
                    {last.reason ? `: ${last.reason}` : ''}
                  </Muted>
                )}
                {offered === rule.name && scheduler.missing && (
                  <SchedulerOffer
                    scheduler={scheduler}
                    onInstalled={() => {
                      setOffered(undefined);
                      change('automations.enable', rule.name);
                    }}
                    onDecline={() => setOffered(undefined)}
                  />
                )}
              </div>
              <div className="flex gap-2">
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
