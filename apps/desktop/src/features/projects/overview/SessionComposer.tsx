import type { Agent, ProjectRow, SessionModel } from '@mesa/core';
import {
  AGENT_LABELS,
  DEFAULT_AGENT,
  FIXED_SHORTCUTS,
  supportsAgentCapability,
  supportsPlanStart,
} from '@mesa/core/browser';
import { Lock, Play, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Kbd } from '@/components/text/Kbd';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { AdvisorField } from '@/features/bots/advisor/AdvisorField';
import { advisorsOf } from '@/features/bots/advisor/advisors';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import { ModelField } from '@/features/models/ModelField';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { companyOf, unusable } from '@/features/organization/company';
import { useSignInContext } from '@/features/organization/useSignIn';
import { AdditionalProjectsField } from '@/features/sessions/fields/AdditionalProjectsField';
import { BackgroundField } from '@/features/sessions/fields/BackgroundField';
import { SessionModeField } from '@/features/sessions/fields/SessionModeField';
import { useCommand } from '@/lib/calls/useCommand';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { cn } from '@/lib/utils';
import { useFoldOnLeave } from './useFoldOnLeave';
import type { OverviewState } from './useOverviewState';

/** What a session starts with: its agent, model, mode, goal, and the branch of its own worktree. */
export type SessionStartInput = {
  agent?: Agent;
  model?: SessionModel['model'];
  mode?: 'plan';
  background?: boolean;
  goal?: string;
  branch?: string;
  /** Its own worktree on a branch Mesa names: with `with` and no branch. */
  worktree?: boolean;
  /** The other projects it also works in, each in a worktree on its branch. */
  with?: string[];
  /** The imported item it starts from (Start session in the Import panel). */
  from?: string;
  /** The advisor it asks and checks with, or `none`; unset is the project's. */
  advisor?: string;
  /** What that advisor checks; unset is both. */
  advisorChecks?: string;
};

/**
 * The project's goal box: one line until focused, then the agent and model, mode, background, other
 * projects it also works in, and where the session starts, in the main checkout or its own
 * worktree on a new branch (always, with another project, on a branch Mesa names unless given).
 * A click or focus elsewhere in the window, or Esc, folds it back to one line with every choice
 * kept, and switching apps leaves it open (useFoldOnLeave). Mod+Enter starts the session.
 * Filled in from an imported item, it names the item, and the session keeps it, until cleared.
 */
export function SessionComposer(props: {
  project: ProjectRow;
  state: OverviewState;
  busy: boolean;
  onStart: (input: SessionStartInput) => void;
}) {
  const { project } = props;
  const { location, setLocation, composerOpen, setComposerOpen, runsWith, setRunsWith } =
    props.state;
  const defaultAgent = useAgentOf(project);
  const selectedAgent = runsWith.agent || defaultAgent || DEFAULT_AGENT;
  const { draft, setDraft } = props.state;
  const projects = useCommand('projects.list').data;
  const config = useCommand('config.get');
  const signIn = useSignInContext();
  const company = companyOf(config.data);
  const allowed = company?.value('agents.allowed') as Agent[] | undefined;
  const refused = allowed !== undefined && !allowed.includes(selectedAgent);
  const { additional: chosen, setAdditional: setChosen } = props.state;
  // The field is hidden for an agent that cannot add a folder, and sends nothing then.
  const extra = supportsAgentCapability(selectedAgent, 'addDir') ? chosen : [];
  const advisors = advisorsOf(useBotsContext()?.bots);
  const its =
    project.overrides.advisor?.name ??
    advisors.find((bot) => bot.advising?.includes(project.name))?.name;
  const { advisor, setAdvisor, advisorChecks, setAdvisorChecks } = props.state;
  const where = extra.length ? 'worktree' : location;
  const goalBox = useRef<HTMLTextAreaElement>(null);
  // Focused when an item fills it in, which opens the composer.
  useEffect(() => {
    if (draft) goalBox.current?.focus();
  }, [draft]);
  const foldOnLeave = useFoldOnLeave(composerOpen, setComposerOpen, props.busy);
  const canStart =
    project.exists && !props.busy && !refused && !unusable(config.error) && !signIn?.locked;
  return (
    <form
      {...foldOnLeave}
      data-testid="project-session-form"
      className="rounded-xl border border-input bg-card/45 px-4 py-3 transition-[border-color,box-shadow] focus-within:border-ring/60 focus-within:ring-[3px] focus-within:ring-ring/80 motion-reduce:transition-none"
      onSubmit={(event) => {
        event.preventDefault();
        const form = event.currentTarget;
        const values = new FormData(form);
        const goal = (form.elements.namedItem('goal') as HTMLTextAreaElement).value;
        const branch = where === 'worktree' ? String(values.get('branch') ?? '').trim() : '';
        props.onStart({
          agent: runsWith.agent || defaultAgent,
          model: runsWith.model || undefined,
          mode:
            supportsPlanStart(selectedAgent) && values.get('mode') === 'plan' ? 'plan' : undefined,
          background:
            supportsAgentCapability(selectedAgent, 'background') &&
            values.get('background') === 'on',
          goal,
          branch: branch || undefined,
          ...(extra.length ? { with: extra, ...(branch ? {} : { worktree: true }) } : {}),
          from: draft?.from,
          ...(advisor && { advisor }),
          ...(advisor && advisorChecks && { advisorChecks }),
        });
      }}
    >
      {draft && (
        <div
          data-testid="project-goal-from"
          className="mb-2 flex min-w-0 items-center gap-2 text-sm"
        >
          <Badge variant="secondary">From</Badge>
          <span className="min-w-0 flex-1 truncate">{draft.title}</span>
          <IconButton label="Clear the item" icon={X} onClick={() => setDraft(undefined)} />
        </div>
      )}
      <Label htmlFor="project-goal" className="sr-only">
        Goal (optional)
      </Label>
      <Textarea
        // A new item's goal fills it in again; clearing it empties it.
        key={draft?.from ?? ''}
        ref={goalBox}
        defaultValue={draft?.goal}
        id="project-goal"
        name="goal"
        data-testid="project-goal"
        rows={composerOpen ? (draft ? 6 : 3) : 1}
        className="min-h-9 resize-none border-0 bg-transparent px-1 shadow-none focus-visible:ring-0 dark:bg-transparent"
        placeholder="What are we shipping? Describe your goal or paste a ticket URL..."
        onFocus={() => setComposerOpen(true)}
        onKeyDown={(event) => {
          if (!canStart || !pressed(event, FIXED_SHORTCUTS.startSession)) return;
          event.preventDefault();
          event.currentTarget.form?.requestSubmit();
        }}
      />
      {/* Kept mounted while folded, so the mode, background, and branch picked stay. */}
      <div
        inert={!composerOpen}
        className={cn(
          'grid transition-[grid-template-rows,opacity] duration-200 ease-out motion-reduce:transition-none',
          composerOpen ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0',
        )}
      >
        <div className="min-h-0 overflow-hidden">
          <div className="flex flex-wrap items-center gap-2 pt-3">
            <div className="w-fit max-w-full">
              <ModelField
                id="project-agent"
                label="Agent"
                framed
                agents="session"
                defaultAgent={defaultAgent}
                value={runsWith}
                onChange={setRunsWith}
              />
            </div>
            <SessionModeField agent={selectedAgent} />
            <BackgroundField agent={selectedAgent} />
            <AdditionalProjectsField
              agent={selectedAgent}
              project={project.name}
              projects={projects}
              value={chosen}
              onChange={setChosen}
            />
            {/* NativeSelect fills its parent; this keeps it as wide as its text in the row. */}
            <div>
              <NativeSelect
                id="session-location"
                size="sm"
                aria-label="Start in"
                value={where}
                disabled={extra.length > 0}
                onChange={(event) => setLocation(event.target.value as 'main' | 'worktree')}
              >
                <NativeSelectOption value="main">Main checkout</NativeSelectOption>
                <NativeSelectOption value="worktree">Own worktree</NativeSelectOption>
              </NativeSelect>
            </div>
            {where === 'worktree' && (
              <Input
                id="project-branch"
                aria-label="Branch"
                name="branch"
                data-testid="project-branch"
                size="sm"
                className="w-48"
                required={!extra.length}
                placeholder={extra.length ? 'Mesa names one' : 'feature/my-work'}
              />
            )}
            {advisors.length > 0 && (
              <AdvisorField
                id="session-advisor"
                label="Advisor"
                size="sm"
                advisors={advisors}
                others={
                  its
                    ? [
                        ['', `${botLabel(its)} (project)`],
                        ['none', 'No advisor'],
                      ]
                    : [['', 'No advisor']]
                }
                value={advisor}
                checks={advisorChecks}
                onAdvisor={(name) => {
                  setAdvisor(name);
                  setAdvisorChecks('');
                }}
                onChecks={setAdvisorChecks}
              />
            )}
            <Button className="ml-auto" size="sm" type="submit" disabled={!canStart}>
              <Play aria-hidden /> Start session
              <Kbd
                shortcut={FIXED_SHORTCUTS.startSession}
                className="ml-1 [&>kbd]:bg-transparent"
              />
            </Button>
          </div>
          {refused && (
            <p
              role="status"
              data-testid="agent-refused"
              className="flex items-center gap-1.5 pt-2 pl-1 text-xs text-muted-foreground"
            >
              <Lock aria-hidden className="size-3" />
              {company?.title} does not allow {AGENT_LABELS[selectedAgent]}. You can start{' '}
              {allowed.map((agent) => AGENT_LABELS[agent]).join(' or ')}.
            </p>
          )}
        </div>
      </div>
    </form>
  );
}
