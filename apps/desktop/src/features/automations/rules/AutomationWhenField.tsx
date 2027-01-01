import type { AutomationRule } from '@mesa/core';
import { AGENT_STATES } from '@mesa/core/browser';
import { GitFork } from 'lucide-react';
import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';
import type { ComponentProps } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { useCommand } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { SchedulePicker } from './SchedulePicker';
import { landed, PR_EVENTS, type PrEvent, TRIGGERS, type When } from './triggers';

/**
 * The rule dialog's When list: one row per trigger, the chosen one opening in place on its
 * detail (a schedule, a file, a state, a pull request event as chips, or a ticket view). The text
 * details and the view are the form's fields; the trigger and the event are the dialog's state.
 */
export function AutomationWhenField(props: {
  /** The project chosen in the form, whose followed views a ticket rule picks from. */
  project?: string;
  when: When;
  schedule: ComponentProps<typeof SchedulePicker>;
  onWhen: (when: When) => void;
  pr: PrEvent;
  onPr: (pr: PrEvent) => void;
  /** The rule whose details the fields start on. */
  rule?: Partial<AutomationRule>;
}) {
  const { rule } = props;
  const detail = {
    cron: <SchedulePicker {...props.schedule} />,
    file: (
      <div className="space-y-1">
        <Label htmlFor="automation-file" className="text-xs text-muted-foreground">
          File path within the project
        </Label>
        <Input
          id="automation-file"
          name="file"
          required
          placeholder="docs/plan.md"
          defaultValue={rule?.file}
        />
      </div>
    ),
    state: (
      <div className="space-y-1">
        <Label htmlFor="automation-state" className="text-xs text-muted-foreground">
          State
        </Label>
        <NativeSelect id="automation-state" name="state" defaultValue={rule?.state}>
          {AGENT_STATES.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </NativeSelect>
      </div>
    ),
    pr: (
      <div className="space-y-2">
        <SectionLabel>Event</SectionLabel>
        <RadioGroupPrimitive.Root
          aria-label="Pull request event"
          value={props.pr}
          onValueChange={(picked) => {
            const found = PR_EVENTS.find(([value]) => value === picked);
            if (found) props.onPr(found[0]);
          }}
          className="flex flex-wrap gap-2"
        >
          {PR_EVENTS.map(([value, label, Icon]) => (
            <RadioGroupPrimitive.Item
              key={value}
              id={`automation-pr-${value}`}
              value={value}
              className="inline-flex items-center gap-1.5 rounded-full border bg-background px-3 py-1 text-xs outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/80 data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground"
            >
              <Icon aria-hidden className="size-3.5" />
              {label}
            </RadioGroupPrimitive.Item>
          ))}
        </RadioGroupPrimitive.Root>
        {landed(props.pr) && (
          <div className="space-y-1">
            <Label htmlFor="automation-again" className="text-xs text-muted-foreground">
              Look again, hours later (optional)
            </Label>
            <Input
              id="automation-again"
              name="again"
              placeholder="2, 8, 24"
              pattern="\s*\d{1,2}(\s*,\s*\d{1,2}){0,5}\s*"
              title="Up to six hours, 1 to 72, the soonest first: 2, 8, 24"
              defaultValue={rule?.again}
            />
          </div>
        )}
        <p className="flex gap-2 text-xs text-muted-foreground">
          <GitFork aria-hidden className="mt-0.5 size-3.5 shrink-0" />
          {landed(props.pr)
            ? "Read from the project's origin. Only what is new after the first look triggers."
            : "Read from the project's origin. Pull requests from forks never trigger."}
        </p>
      </div>
    ),
    // Keyed by project, so a view picked for another project is not saved with this one.
    ticket: (
      <TicketViewField
        key={rule?.savedView ? 'saved' : props.project}
        global={!!rule?.savedView}
        changes={rule?.changes ? props.schedule : undefined}
        project={props.project}
        saved={
          rule?.savedView ??
          (!props.project || props.project === rule?.project ? rule?.view : undefined)
        }
      />
    ),
  };
  return (
    <RadioGroup
      aria-label="When"
      value={props.when}
      onValueChange={(picked) => {
        const found = TRIGGERS.find(([value]) => value === picked);
        if (found) props.onWhen(found[0]);
      }}
      className="gap-1"
    >
      {TRIGGERS.map(([value, label, Icon, hint]) => {
        const chosen = props.when === value;
        const ticket = value === 'ticket';
        const detailHint = ticket && rule?.savedView ? 'From a saved view' : hint;
        return (
          <div
            key={value}
            className={cn(
              'rounded-md border border-transparent',
              chosen && 'border-border bg-background shadow-xs',
            )}
          >
            <label
              htmlFor={`automation-when-${value}`}
              className="flex cursor-pointer items-center gap-3 px-3 py-2"
            >
              <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              <span className="min-w-0 flex-1">
                <span className="block text-sm font-medium">
                  {ticket && rule?.changes ? 'Ticket changes' : label}
                </span>
                {detailHint && chosen && (
                  <span className="block text-xs text-muted-foreground">{detailHint}</span>
                )}
              </span>
              <RadioGroupItem id={`automation-when-${value}`} value={value} />
            </label>
            {chosen && <div className="px-3 pb-3 pl-10">{detail[value]}</div>}
          </div>
        );
      })}
    </RadioGroup>
  );
}

/** The followed view a ticket rule watches, or every one; read when the ticket row opens. */
function TicketViewField(props: {
  project?: string;
  /** The view the rule has, an option before the views are read. */
  saved?: string;
  global: boolean;
  changes?: ComponentProps<typeof SchedulePicker>;
}) {
  const views = useCommand('tickets.views');
  const followed = (views.data ?? []).filter(
    (v) => props.global || (props.project && v.following.includes(props.project)),
  );
  const names = [
    ...new Set([...(props.saved ? [props.saved] : []), ...followed.map((v) => v.name)]),
  ];
  return (
    <div className="space-y-1">
      <Label htmlFor="automation-view" className="text-xs text-muted-foreground">
        View
      </Label>

      <NativeSelect
        id="automation-view"
        name={props.global ? 'savedView' : 'view'}
        defaultValue={props.saved}
      >
        {!props.global && <option value="">Any followed view</option>}
        {names.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
      </NativeSelect>
      {props.changes && <SchedulePicker {...props.changes} />}
      {!props.global && views.data && followed.length === 0 && (
        <p className="text-xs text-muted-foreground">
          {props.project ?? 'This project'} follows no ticket view yet: follow one in its Tickets
          tab. Until then the rule queues nothing.
        </p>
      )}
      {views.error && <ErrorLine className="text-xs">{views.error.message}</ErrorLine>}
    </div>
  );
}
