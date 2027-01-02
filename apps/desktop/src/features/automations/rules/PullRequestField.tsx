import type { AutomationRule } from '@mesa/core';
import { GitFork } from 'lucide-react';
import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { landed, PR_EVENTS, type PrEvent } from './triggers';
import { usePullLimits } from './usePullLimits';

/** What starts a pull request rule: its event, and the pull requests it is limited to. */
export function PullRequestField(props: {
  project?: string;
  pr: PrEvent;
  onPr: (pr: PrEvent) => void;
  /** The rule whose details the fields start on. */
  rule?: Partial<AutomationRule>;
}) {
  const { pr, rule } = props;
  return (
    <div className="space-y-3">
      <SectionLabel>Event</SectionLabel>
      <RadioGroupPrimitive.Root
        aria-label="Pull request event"
        value={pr}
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
      {landed(pr) && (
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
      {pr !== 'released' && (
        <PullLimitFields
          // The limits of another project are not this one's.
          key={props.project}
          project={props.project}
          pr={pr}
          rule={!props.project || props.project === rule?.project ? rule : undefined}
        />
      )}
      <p className="flex gap-2 text-xs text-muted-foreground">
        <GitFork aria-hidden className="mt-0.5 size-3.5 shrink-0" />
        {landed(pr)
          ? "Read from the project's origin. Only what is new after the first look triggers."
          : "Read from the project's origin. Pull requests from forks never trigger."}
      </p>
    </div>
  );
}

/** Who opened it, a label on it and the branch it goes into, each any when empty. */
function PullLimitFields(props: { project?: string; pr: PrEvent; rule?: Partial<AutomationRule> }) {
  const { known, labels, found, typing, left } = usePullLimits(props.project, props.rule);
  const field = (key: 'author' | 'label' | 'into', label: string, names: string[] = []) => (
    <>
      <Label htmlFor={`automation-${key}`} className="text-xs text-muted-foreground">
        {label}
      </Label>
      <Input
        id={`automation-${key}`}
        name={key}
        list={`automation-${key}-names`}
        placeholder="Any"
        maxLength={255}
        autoComplete="off"
        defaultValue={props.rule?.[key]}
        onChange={typing}
        onBlur={(e) => left(key, e.target.value)}
        className="h-8"
      />
      <datalist id={`automation-${key}-names`}>
        {names.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
    </>
  );
  return (
    <div className="space-y-2">
      <SectionLabel>Only pull requests with</SectionLabel>
      <div className="grid grid-cols-[4.5rem_minmax(0,1fr)] items-center gap-x-2 gap-y-2">
        {field('author', 'Author', known?.authors)}
        {labels && field('label', 'Label', known?.labels)}
        {field('into', 'Into branch', known?.targets)}
      </div>
      <div className="space-y-1 text-xs text-muted-foreground" aria-live="polite">
        {!labels && <p>Pull requests on Bitbucket have no labels, so there is none to pick.</p>}
        {found && <p data-testid="automation-pulls-found">{foundWords(found)}</p>}
        {props.pr === 'conflicted' && known?.provider === 'bitbucket' && (
          <p>Bitbucket is asked about conflicts about every ten minutes.</p>
        )}
      </div>
    </div>
  );
}

function foundWords({
  matches = 0,
  open = 0,
  more,
}: {
  matches?: number;
  open?: number;
  more?: boolean;
}) {
  const all = more ? `the newest ${open}` : open;
  if (matches > 0) return `${matches} of ${all} open pull requests match now.`;
  return more
    ? `None of ${all} open pull requests matches now.`
    : 'No open pull request matches now. The rule waits for one that does.';
}
