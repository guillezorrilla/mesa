import type { AutomationRule } from '@mesa/core';
import {
  AGENT_LABELS,
  AGENT_NAMES,
  AGENT_STATES,
  describeAutomation,
  GENERAL_PROJECT,
} from '@mesa/core/browser';
import {
  Info,
  type LucideIcon,
  Quote,
  RefreshCw,
  Send,
  SquareTerminal,
  WandSparkles,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { modelAgents } from '@/features/models/modelAgents';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useOptional, useRun } from '@/lib/calls/useCommand';
import { PlaceText } from '@/lib/place/PlaceText';
import { InstallFailure } from '../scheduler/SchedulerStep';
import { useScheduler } from '../scheduler/useScheduler';
import { AutomationWhenField } from './AutomationWhenField';
import { cronOf } from './schedule';
import type { PrEvent, When } from './triggers';

const ACTIONS: [AutomationRule['run'], string, LucideIcon][] = [
  ['open', 'Open a session', SquareTerminal],
  ['send', 'Send a prompt', Send],
  ['skill', 'Run a skill', WandSparkles],
  ['refresh', 'Refresh items', RefreshCw],
];

/** A rule that starts an agent of its own, not one that types to a session there is. */
const runsAgent = (action: AutomationRule['run']) => action !== 'send' && action !== 'ask';

/** The fields of the form `el` is in. */
const fieldsOf = (el: HTMLElement | null) => {
  const form = el?.closest('form');
  return form ? new FormData(form) : undefined;
};

/** The rule the form's fields and the chosen trigger, event and action make. */
function ruleOf(
  data: FormData,
  when: When,
  pr: PrEvent,
  action: AutomationRule['run'],
  bot?: string,
): AutomationRule {
  const value = (name: string) => String(data.get(name) ?? '');
  const rule: AutomationRule = {
    name: value('name'),
    project: value('project'),
    enabled: true,
    when,
    run: action,
    guardrail: value('guardrail') === 'allow' ? 'allow' : 'ask',
  };
  if (when === 'cron') rule.cron = cronOf(data);
  if (when === 'file') rule.file = value('file');
  if (when === 'state') rule.state = AGENT_STATES.find((s) => s === value('state'));
  if (when === 'pr') rule.pr = pr;
  if (when === 'ticket' && value('view')) rule.view = value('view');
  if (action === 'skill') {
    rule.skill = value('skill');
    rule.args = value('args').split('\n').filter(Boolean);
  }
  if (action === 'send') {
    rule.session = value('session');
    rule.prompt = value('prompt');
  }
  if (action === 'ask') {
    rule.bot = bot;
    rule.prompt = value('prompt');
  }
  if (action === 'open') rule.goal = value('goal');
  if (action === 'refresh') rule.notes = data.get('notes') === 'on';
  if (runsAgent(action)) rule.agent = AGENT_NAMES.find((agent) => agent === value('agent'));
  return rule;
}

/**
 * A rule's trigger, action and explicit permission choice, in two panes: the name, the action
 * and its details on the left with the sentence the rule reads as; the project, the trigger, the
 * agent and the permission in a sidebar. Saving never starts it, and installs the scheduler first
 * when there is none to run it.
 */
export function AutomationRuleDialog(props: {
  /** The project chosen at first. */
  project?: string;
  /** The rule asks this bot, and does nothing else. */
  bot?: string;
  /** The rule to change, its fields filled in; without one the dialog adds a rule. */
  rule?: AutomationRule;
  /** What a new rule's fields start on. */
  start?: Partial<AutomationRule>;
  onClose: () => void;
  onChanged: () => void;
}) {
  const was = props.rule;
  const from = was ?? props.start;
  const [when, setWhen] = useState<When>(!from?.when || from.when === 'asked' ? 'cron' : from.when);
  const [pr, setPr] = useState<PrEvent>(from?.pr ?? 'check-failed');
  const [action, setAction] = useState<AutomationRule['run']>(
    from?.run ?? (props.bot ? 'ask' : 'refresh'),
  );
  // The fields as last typed, for the sentence; taken again on each change.
  const [fields, setFields] = useState<FormData>();
  const projects = useCommand('projects.list');
  const [picked, setPicked] = useState(from?.project ?? props.project);
  // A bot works in General too, which is then the first choice.
  const project =
    picked ??
    (props.bot ? GENERAL_PROJECT : (projects.data?.find(({ exists }) => exists)?.name ?? ''));
  const agents = modelAgents(useOptional('agents.models').data, from?.agent);
  const run = useRun();
  const { act, acting } = useAct();
  const scheduler = useScheduler();
  /** Adding a rule installs what runs it; changing one only saves it. */
  const installs = !was && scheduler.missing;
  const pane = useRef<HTMLDivElement>(null);
  // A picked project is no change event of the form.
  useEffect(() => {
    if (project) setFields(fieldsOf(pane.current));
  }, [project]);
  const sentence = fields && describeAutomation(ruleOf(fields, when, pr, action, props.bot));
  const field = (id: 'prompt' | 'goal' | 'session' | 'skill', label: string, multiline = false) => (
    <div className="space-y-1">
      <Label htmlFor={`automation-${id}`}>{label}</Label>
      {multiline ? (
        <Textarea
          id={`automation-${id}`}
          name={id}
          required
          maxLength={20000}
          defaultValue={from?.[id]}
          className="min-h-40"
        />
      ) : (
        <Input id={`automation-${id}`} name={id} required defaultValue={from?.[id]} />
      )}
    </div>
  );
  return (
    <ActionDialog
      testId="automation-rule-dialog"
      title={was ? 'Edit automation' : 'Add automation'}
      description="Rules belong to this profile."
      size="split"
      note={
        <>
          <Info aria-hidden className="size-3.5 shrink-0" />
          <span>
            <PlaceText>
              {installs &&
                "It runs on Mesa's scheduler, one small background job this installs on your Mac. "}
            </PlaceText>
            {was
              ? 'An event rule you change takes a first look again, which queues nothing.'
              : 'Event rules start after a first look that queues nothing.'}
            {scheduler.failed && <InstallFailure message={scheduler.failed} />}
          </span>
        </>
      }
      submit={{
        label: installs
          ? scheduler.failed
            ? 'Try again'
            : 'Install scheduler and add'
          : was
            ? 'Save rule'
            : 'Add rule',
        testId: was ? 'automation-save' : 'automation-add',
        // A bot works in General too.
        disabled: acting || !(props.bot ? projects.data : projects.data?.some((p) => p.exists)),
      }}
      onCancel={props.onClose}
      onSubmit={(form) => {
        const rule = ruleOf(new FormData(form), when, pr, action, props.bot);
        void act(async () => {
          if (installs && !(await scheduler.install())) return undefined;
          const saved = was
            ? await run('automations.edit', {
                name: was.name,
                rule: { ...rule, enabled: was.enabled },
              })
            : await run('automations.add', { rule });
          if (saved) {
            props.onChanged();
            props.onClose();
          }
          return undefined;
        });
      }}
    >
      <div
        ref={pane}
        onChange={(e) => setFields(fieldsOf(e.currentTarget))}
        className="grid md:grid-cols-[minmax(0,1fr)_20rem]"
      >
        <div className="min-w-0 space-y-5 p-6">
          <div>
            <Label htmlFor="automation-name" className="sr-only">
              Name
            </Label>
            <Input
              id="automation-name"
              name="name"
              required
              placeholder="Rule name"
              defaultValue={from?.name}
              className="h-auto border-transparent px-0 text-2xl font-semibold shadow-none md:text-2xl dark:bg-transparent"
            />
          </div>
          {!props.bot && (
            <div className="space-y-2">
              <SectionLabel>What should it do?</SectionLabel>
              <SegmentedControl
                label="Action"
                value={action}
                onChange={setAction}
                className="w-fit"
                options={ACTIONS.map(([value, label, Icon]) => [
                  value,
                  <span key={value} className="flex items-center gap-1.5">
                    <Icon aria-hidden className="size-3.5" />
                    {label}
                  </span>,
                ])}
              />
            </div>
          )}
          {action === 'ask' && field('prompt', `What to ask ${props.bot}`, true)}
          {action === 'open' && field('goal', 'Goal', true)}
          {action === 'send' && (
            <>
              {field('session', 'Session ID')}
              {field('prompt', 'Prompt', true)}
            </>
          )}
          {action === 'skill' && (
            <>
              {field('skill', 'Skill name')}
              <div className="space-y-1">
                <Label htmlFor="automation-args">Arguments (one per line)</Label>
                <Textarea id="automation-args" name="args" defaultValue={from?.args?.join('\n')} />
              </div>
            </>
          )}
          {action === 'refresh' && (
            <Label className="flex items-center gap-2">
              <input type="checkbox" name="notes" defaultChecked={from?.notes} />
              Write notes for changed items
            </Label>
          )}
          {sentence && (
            <p
              data-testid="automation-sentence"
              className="flex items-start gap-2 rounded-md border bg-muted/50 px-3 py-2 text-sm"
            >
              <Quote aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
              {sentence}
            </p>
          )}
        </div>
        <aside className="min-w-0 space-y-5 border-t bg-muted/40 p-6 md:border-t-0 md:border-l">
          <div className="space-y-2">
            <SectionLabel>
              <label htmlFor="automation-project">Project</label>
            </SectionLabel>
            <ProjectField
              id="automation-project"
              framed
              projects={projects.data}
              general={Boolean(props.bot)}
              value={project}
              onChange={setPicked}
            />
            <input type="hidden" name="project" value={project} />
            {projects.error && (
              <p role="alert" className="text-sm text-destructive">
                {projects.error.message}
              </p>
            )}
          </div>
          <div className="space-y-2">
            <SectionLabel>When</SectionLabel>
            <AutomationWhenField
              project={fields?.get('project')?.toString()}
              when={when}
              onWhen={setWhen}
              pr={pr}
              onPr={setPr}
              rule={from}
            />
          </div>
          <div className="space-y-5">
            {runsAgent(action) && (
              <div className="space-y-2">
                <SectionLabel>
                  <label htmlFor="automation-agent">Agent</label>
                </SectionLabel>
                <NativeSelect id="automation-agent" name="agent" defaultValue={from?.agent}>
                  {agents.map((agent) => (
                    <option key={agent} value={agent}>
                      {AGENT_LABELS[agent]}
                    </option>
                  ))}
                </NativeSelect>
              </div>
            )}
            <div className="space-y-2">
              <SectionLabel>
                <label htmlFor="automation-guardrail">Permission</label>
              </SectionLabel>
              <NativeSelect
                id="automation-guardrail"
                name="guardrail"
                defaultValue={from?.guardrail ?? (props.bot && 'allow')}
              >
                <option value="ask">Ask first</option>
                <option value="allow">Run unattended</option>
              </NativeSelect>
            </div>
          </div>
        </aside>
      </div>
    </ActionDialog>
  );
}
