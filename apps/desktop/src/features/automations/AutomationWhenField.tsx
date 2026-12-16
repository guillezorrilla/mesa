import type { AutomationRule } from '@mesa/core';
import { AGENT_STATES } from '@mesa/core/browser';
import {
  Activity,
  CircleCheck,
  CircleX,
  Clock,
  FileDiff,
  GitFork,
  GitPullRequest,
  type LucideIcon,
  MessageCircle,
  MessageSquareText,
  Ticket,
  UserCheck,
} from 'lucide-react';
import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';
import { SectionLabel } from '@/components/SectionLabel';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { useCommand } from '@/lib/useCommand';
import { cn } from '@/lib/utils';

/** What a person's rule starts on: `asked` is Mesa's own. */
export type When = Exclude<AutomationRule['when'], 'asked'>;
export type PrEvent = NonNullable<AutomationRule['pr']>;

export const TRIGGERS: [When, string, LucideIcon, string?][] = [
  ['cron', 'Schedule', Clock],
  ['file', 'File changes', FileDiff],
  ['state', 'Session state', Activity],
  ['pr', 'Pull request', GitPullRequest, 'GitHub (gh) or Bitbucket (twg)'],
  ['ticket', 'New ticket', Ticket, "From the project's followed ticket views"],
];

/** The pull request events a rule can start on, as core's rule schema names them. */
const PR_EVENTS: [PrEvent, string, LucideIcon][] = [
  ['opened', 'Opened', GitPullRequest],
  ['check-failed', 'Check fails', CircleX],
  ['checks-passed', 'Checks pass', CircleCheck],
  ['review-asked', 'Your review is asked', UserCheck],
  ['review', 'Review', MessageSquareText],
  ['comment', 'Comment', MessageCircle],
];

/**
 * The rule dialog's When list: one row per trigger, the chosen one opening in place on its
 * detail (a cron, a file, a state, a pull request event as chips, or a ticket view). The text
 * details and the view are the form's fields; the trigger and the event are the dialog's state.
 */
export function AutomationWhenField(props: {
  /** The project chosen in the form, whose followed views a ticket rule picks from. */
  project?: string;
  when: When;
  onWhen: (when: When) => void;
  pr: PrEvent;
  onPr: (pr: PrEvent) => void;
}) {
  const text = (id: string, label: string, placeholder: string) => (
    <div className="space-y-1">
      <Label htmlFor={`automation-${id}`} className="text-xs text-muted-foreground">
        {label}
      </Label>
      <Input id={`automation-${id}`} name={id} required placeholder={placeholder} />
    </div>
  );
  const detail = {
    cron: text('cron', 'Cron (minute hour day month weekday)', '0 9 * * 1-5'),
    file: text('file', 'File path within the project', 'docs/plan.md'),
    state: (
      <div className="space-y-1">
        <Label htmlFor="automation-state" className="text-xs text-muted-foreground">
          State
        </Label>
        <NativeSelect id="automation-state" name="state">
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
              className="inline-flex items-center gap-1.5 rounded-full border bg-background px-3 py-1 text-xs outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground"
            >
              <Icon aria-hidden className="size-3.5" />
              {label}
            </RadioGroupPrimitive.Item>
          ))}
        </RadioGroupPrimitive.Root>
        <p className="flex gap-2 text-xs text-muted-foreground">
          <GitFork aria-hidden className="mt-0.5 size-3.5 shrink-0" />
          Read from the project's origin. Pull requests from forks never trigger.
        </p>
      </div>
    ),
    // Keyed by project, so a view picked for another project is not saved with this one.
    ticket: <TicketViewField key={props.project} project={props.project} />,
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
                <span className="block text-sm font-medium">{label}</span>
                {hint && chosen && (
                  <span className="block text-xs text-muted-foreground">{hint}</span>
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
function TicketViewField(props: { project?: string }) {
  const views = useCommand('tickets.views');
  const followed = (views.data ?? []).filter(
    (v) => props.project && v.following.includes(props.project),
  );
  return (
    <div className="space-y-1">
      <Label htmlFor="automation-view" className="text-xs text-muted-foreground">
        View
      </Label>
      <NativeSelect id="automation-view" name="view">
        <option value="">Any followed view</option>
        {followed.map((v) => (
          <option key={v.name} value={v.name}>
            {v.name}
          </option>
        ))}
      </NativeSelect>
      {views.data && followed.length === 0 && (
        <p className="text-xs text-muted-foreground">
          {props.project ?? 'This project'} follows no ticket view yet: follow one in its Tickets
          tab. Until then the rule queues nothing.
        </p>
      )}
      {views.error && (
        <p role="alert" className="text-xs text-destructive">
          {views.error.message}
        </p>
      )}
    </div>
  );
}
