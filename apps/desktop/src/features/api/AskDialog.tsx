import type { ProjectRow } from '@mesa/core';
import { type ApiRequest, type ApiResponse, GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { warningOf } from '@/components/status/Toast';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { methods } from './editor/methodColor';

const prompts = {
  ask: '',
  explain: 'Explain what this HTTP exchange tells me and what to check next. Do not resend it.',
  trace:
    'Trace this request through the repository. Show the likely handler and relevant files without changing code or sending requests.',
  tests:
    'If a project is linked, find existing tests for this route and cite the files. Suggest missing cases with expected status, JSON pointers and timing where justified. Do not send requests or edit files.',
};

type Props = {
  linkedProject?: string;
  linkedCheckout?: string;
  tests?: boolean;
  projects: ProjectRow[];
  request?: ApiRequest;
  response?: ApiResponse;
  onSession: (id: string) => void;
  close: () => void;
};

// A path can contain a secret even when it looks like an ordinary word.
function contextOf(request?: ApiRequest, response?: ApiResponse) {
  const exchange = response?.exchange;
  const method = exchange?.method ?? request?.method;
  if (!method || !methods.includes(method)) return '';
  const parts = [method];
  const path =
    exchange?.route ??
    request?.url.match(/^(?:https?:\/\/[^/?#]+|\{\{[^{}?#/]+\}\})(\/[^?#]*)/i)?.[1];
  if (path) {
    const route = path
      .split('/')
      .filter(Boolean)
      .slice(0, 8)
      .map((part) => (['api', 'v1', 'v2', 'v3', 'graphql'].includes(part) ? part : ':segment'));
    parts.push(`/${route.join('/')}`);
  }
  if (response && Number.isInteger(response.status) && Number.isSafeInteger(response.elapsedMs)) {
    parts.push(`HTTP ${response.status}`, `${response.elapsedMs} ms`);
  }
  return parts.join(' ');
}

function useAskSession({ linkedProject, linkedCheckout, projects, onSession, close }: Props) {
  const call = useCall();
  const { act, acting } = useAct();
  const [error, setError] = useState<string>();
  const [project, setProject] = useState<string>(
    projects.find((p) => p.name === linkedProject && !p.hidden)?.name ?? GENERAL_PROJECT,
  );
  const [runsWith, setRunsWith] = useState<RunsWith>({ agent: '', model: '' });
  const [location, setLocation] = useState<'source' | 'main'>('source');
  const available = projects.filter((p) => !p.hidden);
  const selected = available.find((p) => p.name === project);
  const sourceCheckout = project === linkedProject ? linkedCheckout : undefined;
  const defaultAgent = useAgentOf(selected);
  const general = project === GENERAL_PROJECT;
  const start = (goal: string) =>
    act(async () => {
      setError(undefined);
      const opened = await call('sessions.open', {
        ...(general
          ? { general: true }
          : { project, checkout: location === 'source' ? sourceCheckout : undefined }),
        agent: runsWith.agent || undefined,
        model: runsWith.model || undefined,
        goal,
      });
      if (!opened.ok) {
        setError(opened.error.message);
        return undefined;
      }
      close();
      onSession(opened.data.id);
      return warningOf(opened.data);
    });
  return {
    acting,
    error,
    start,
    general,
    ready: general || selected?.exists,
    checkout: sourceCheckout && {
      value: location,
      onChange: (next: typeof location) => {
        setError(undefined);
        setLocation(next);
      },
    },
    project: { projects: available, value: project, onChange: setProject },
    agent: { defaultAgent, value: runsWith, onChange: setRunsWith },
  };
}

export function AskDialog(props: Props) {
  const session = useAskSession(props);
  const [context] = useState(() => contextOf(props.request, props.response));
  const [include, setInclude] = useState(true);
  const [kind, setKind] = useState<keyof typeof prompts>(
    props.tests ? 'tests' : context ? 'explain' : 'ask',
  );
  const [drafts, setDrafts] = useState(prompts);
  const edited = Object.entries(prompts).some(
    ([key, initial]) => drafts[key as keyof typeof prompts] !== initial,
  );
  const goal = drafts[kind].trim();
  const needsProject = kind === 'trace' && session.general;
  const disabled = !goal || session.acting || !session.ready || needsProject;
  return (
    <ActionDialog
      title="Ask AI"
      description="Your first message starts a new Mesa session. Leave out secrets."
      testId="api-ask"
      size="medium"
      kept
      dirty={!session.acting && edited}
      error={session.error}
      note={needsProject ? 'Choose a project to trace the request.' : undefined}
      submit={{
        testId: 'api-ask-start',
        label: session.acting ? 'Starting...' : 'Start session',
        disabled,
      }}
      onCancel={() => {
        if (!session.acting) props.close();
      }}
      onSubmit={() => {
        if (!disabled) void session.start(include && context ? `${goal}\n\n${context}` : goal);
      }}
    >
      <SegmentedControl<keyof typeof prompts>
        label="Question type"
        options={[
          ['ask', 'Ask'],
          ['explain', 'Explain'],
          ['trace', 'Trace in repo'],
          ['tests', 'Suggest tests'],
        ]}
        value={kind}
        onChange={setKind}
        disabled={session.acting}
        wide
      />
      <div className="grid gap-2">
        <Label htmlFor="api-ask-goal">First message</Label>
        <Textarea
          id="api-ask-goal"
          rows={4}
          placeholder="What would you like to know?"
          value={drafts[kind]}
          onChange={(event) => setDrafts({ ...drafts, [kind]: event.target.value })}
          disabled={session.acting}
        />
      </div>
      {context && (
        <div className="grid gap-2">
          <Label htmlFor="api-ask-context">
            <Checkbox
              id="api-ask-context"
              checked={include}
              onCheckedChange={(checked) => setInclude(checked === true)}
              disabled={session.acting}
              aria-describedby="api-ask-preview"
            />
            Include redacted context
          </Label>
          <code id="api-ask-preview" className="break-words pl-6 text-muted-foreground text-xs">
            {context}
          </code>
        </div>
      )}
      <div>
        <ProjectField {...session.project} general disabled={session.acting} />
        {session.checkout && (
          <SegmentedControl
            label="Session checkout"
            options={[
              ['source', 'Source checkout'],
              ['main', 'Main checkout'],
            ]}
            {...session.checkout}
            disabled={session.acting}
            wide
          />
        )}
        <ModelField {...session.agent} label="Agent" agents="session" disabled={session.acting} />
      </div>
    </ActionDialog>
  );
}
