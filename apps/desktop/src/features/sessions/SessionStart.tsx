import type { Agent, ProjectRow, SessionModel } from '@mesa/core';
import { DEFAULT_AGENT, supportsAgentCapability } from '@mesa/core/browser';
import { FolderPlus, Send } from 'lucide-react';
import { useState } from 'react';
import { RetryState } from '@/components/status/RetryState';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { unusable } from '@/features/organization/company';
import { useSignInContext } from '@/features/organization/useSignIn';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import type { CommandError } from '@/lib/calls/useCommand';
import { AdditionalProjectsField } from './fields/AdditionalProjectsField';
import { ProjectField } from './fields/ProjectField';

/** A session opened with a first message: from the empty Sessions screen, or on an error in Logs. */
export type NewSessionInput = {
  project?: string;
  agent?: Agent;
  model?: SessionModel['model'];
  goal?: string;
  worktree?: boolean;
  /** The other projects it also works in, each in a worktree on its branch. */
  with?: string[];
};

export function SessionStart(props: {
  projects?: readonly ProjectRow[];
  projectsError?: CommandError;
  onRetryProjects?: () => void;
  disabled: boolean;
  onOpen: (input: NewSessionInput) => void;
  onAddProject?: (request: ProjectAddRequest) => void;
}) {
  const signIn = useSignInContext();
  const disabled = props.disabled || !!signIn?.locked;
  const [goal, setGoal] = useState('');
  const [chosen, setChosen] = useState('');
  const [runsWith, setRunsWith] = useState<RunsWith>({ agent: '', model: '' });
  const [extra, setExtra] = useState<string[]>([]);
  const projects = props.projects?.filter((project) => !project.hidden);
  const project = chosen
    ? projects?.find((project) => project.name === chosen)
    : projects?.find((project) => project.exists);
  const defaultAgent = useAgentOf(project);
  // The agent it starts with: the one picked, else the project's, else the default.
  const agent = runsWith.agent || defaultAgent || DEFAULT_AGENT;
  // The field is hidden for an agent that cannot add a folder, and sends nothing then.
  const sent = supportsAgentCapability(agent, 'addDir') ? extra : [];
  return (
    <div data-testid="session-start" className="flex min-h-0 flex-1 items-center justify-center">
      {!projects && unusable(props.projectsError) ? (
        // The bar above says why, and checks again.
        <Muted>Choose a running session on the left to go on with it.</Muted>
      ) : !projects && props.projectsError ? (
        <RetryState
          title="Your projects could not be read"
          message={props.projectsError.message}
          onRetry={() => props.onRetryProjects?.()}
        />
      ) : !projects ? (
        <Working>Loading projects</Working>
      ) : projects.length === 0 ? (
        <Button
          data-testid="empty-add-project"
          onClick={(event) =>
            props.onAddProject?.({ kind: 'local', returnFocus: event.currentTarget })
          }
        >
          <FolderPlus aria-hidden /> Add project
        </Button>
      ) : (
        <form
          className="w-full max-w-3xl space-y-4"
          onSubmit={(event) => {
            event.preventDefault();
            if (!disabled && project?.exists)
              props.onOpen({
                project: project.name,
                agent: runsWith.agent || undefined,
                model: runsWith.model || undefined,
                goal,
                ...(sent.length ? { with: sent, worktree: true } : {}),
              });
          }}
        >
          <Label htmlFor="session-start-goal" className="sr-only">
            First message
          </Label>
          <div className="flex items-end gap-2 rounded-xl border border-input bg-card/45 p-4 focus-within:border-ring">
            <Textarea
              id="session-start-goal"
              data-testid="session-start-goal"
              placeholder="What's the mission? Describe your goal or paste a ticket URL..."
              rows={3}
              value={goal}
              disabled={disabled}
              onChange={(event) => setGoal(event.target.value)}
              className="min-h-20 resize-none border-0 bg-transparent px-1 shadow-none focus-visible:ring-0 dark:bg-transparent"
            />
            <Button
              type="submit"
              size="icon"
              aria-label="Start session"
              data-testid="session-start-submit"
              disabled={disabled || !project?.exists}
            >
              <Send aria-hidden />
            </Button>
          </div>
          <div className="mx-auto w-full max-w-md">
            <ProjectField
              id="session-start-project"
              projects={projects}
              value={project?.name ?? ''}
              disabled={disabled}
              onChange={(name) => {
                setChosen(name);
                setExtra((names) => names.filter((each) => each !== name));
              }}
            />
            <ModelField
              id="session-start-agent"
              label="Agent"
              agents="session"
              defaultAgent={defaultAgent}
              value={runsWith}
              disabled={disabled}
              onChange={setRunsWith}
            />
          </div>
          <div className="mx-auto flex w-fit max-w-full flex-wrap items-center gap-2">
            <AdditionalProjectsField
              agent={agent}
              project={project?.name}
              projects={projects}
              value={extra}
              onChange={setExtra}
              disabled={disabled}
            />
          </div>
        </form>
      )}
    </div>
  );
}
