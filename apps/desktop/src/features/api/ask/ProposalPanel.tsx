import type { TreeRow } from '@mesa/core';
import { type ApiProposal, type ApiRequest, GENERAL_PROJECT } from '@mesa/core/browser';
import { Undo2 } from 'lucide-react';
import { useRef, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Notice } from '@/components/status/Notice';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { StateBadge } from '@/features/sessions/state/StateBadge';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import type { Conversation, Turn } from './threads';
import type { useProposal } from './useProposal';

const same = (a: ApiRequest | undefined, b: ApiRequest) => JSON.stringify(a) === JSON.stringify(b);

/** What the person can do with an answer: correct the draft request, or start its fix or test task. */
export function ProposalPanel(props: {
  fixRow?: TreeRow;
  conversation: Conversation;
  turn: Turn;
  read: ReturnType<typeof useProposal>;
  request?: ApiRequest;
  onRequest: (request: ApiRequest) => void;
  onTurn: (patch: Partial<Turn>) => void;
  onSession: (id: string) => void;
}) {
  const { conversation, turn, request, read } = props;
  const general = conversation.project === GENERAL_PROJECT;
  if (turn.applied)
    return same(request, turn.applied.after) ? (
      <Applied {...props} applied={turn.applied} />
    ) : (
      <p className="text-muted-foreground text-xs">
        The correction was applied. You have edited the request since.
      </p>
    );
  const { fix } = turn;
  if (fix)
    return (
      <div className="flex flex-wrap items-center gap-2">
        {props.fixRow && <StateBadge state={props.fixRow.lastState.state} />}
        <Button
          type="button"
          size="sm"
          variant="outline"
          className="justify-self-start"
          onClick={() => props.onSession(fix)}
        >
          {turn.kind === 'tests' ? 'Open test session' : 'Open fix session'}
        </Button>
      </div>
    );
  if (read?.error) return <ErrorLine>{read.error}</ErrorLine>;
  if (!read) return null;
  const { data, confirm } = read;
  if (data?.kind === 'stale')
    return (
      <Notice tone="warning" title="Inconclusive: the code changed">
        The project's code changed after this question, or could not be compared. Ask again to check
        the current code.
      </Notice>
    );
  if (data?.kind === 'fix' && !general)
    return <FixTask key={data.task} {...props} task={data.task} confirm={confirm} />;
  if (data?.kind !== 'request' || !request) return null;
  return <Correction {...props} request={request} proposal={data} confirm={confirm} />;
}

function Correction({
  proposal,
  request,
  confirm,
  onRequest,
  onTurn,
}: {
  proposal: Extract<ApiProposal, { kind: 'request' }>;
  request: ApiRequest;
  confirm: () => Promise<boolean>;
  onRequest: (request: ApiRequest) => void;
  onTurn: (patch: Partial<Turn>) => void;
}) {
  const { act, acting } = useAct();
  const apply = () =>
    act(async () => {
      if (await confirm()) {
        onRequest(proposal.request);
        onTurn({ applied: { before: request, after: proposal.request } });
      }
      return undefined;
    });
  return (
    <section aria-label="Suggested request" className="grid gap-2 rounded-lg border bg-panel p-3">
      <h4 className="font-medium text-sm">Suggested request</h4>
      <dl className="grid gap-2 font-mono text-xs [overflow-wrap:anywhere]">
        {proposal.changes.map((change) => (
          <div key={`${change.in}:${change.at}`} className="grid gap-0.5">
            <dt className="text-muted-foreground">
              {change.in} {change.at}
            </dt>
            {change.before !== null && (
              <dd className="text-state-failed">
                <del className="no-underline">- {change.before}</del>
              </dd>
            )}
            {change.after !== null && (
              <dd className="text-state-idle">
                <ins className="no-underline">+ {change.after}</ins>
              </dd>
            )}
          </div>
        ))}
      </dl>
      <div className="flex flex-wrap items-center gap-3">
        <Button type="button" size="sm" disabled={acting} onClick={apply}>
          Apply to draft
        </Button>
        <span className="text-muted-foreground text-xs">Nothing is sent or saved.</span>
      </div>
    </section>
  );
}

function Applied({
  applied,
  onRequest,
  onTurn,
}: {
  applied: NonNullable<Turn['applied']>;
  onRequest: (request: ApiRequest) => void;
  onTurn: (patch: Partial<Turn>) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-lg border bg-panel px-3 py-2 text-sm">
      <span className="mr-auto">Correction applied to the draft. Send it when you are ready.</span>
      <Button
        type="button"
        size="sm"
        variant="outline"
        onClick={() => {
          onRequest(applied.before);
          onTurn({ applied: undefined });
        }}
      >
        <Undo2 />
        Undo
      </Button>
    </div>
  );
}

function FixTask(props: {
  conversation: Conversation;
  turn: Turn;
  task: string;
  confirm: () => Promise<boolean>;
  onTurn: (patch: Partial<Turn>) => void;
  onSession: (id: string) => void;
}) {
  const { conversation, turn } = props;
  const call = useCall();
  const { act, acting } = useAct();
  const tests = turn.kind === 'tests';
  const [task, setTask] = useState(props.task);
  // Gone once the person closed or left this chat: the session then starts without taking them to it.
  const panel = useRef<HTMLElement>(null);
  const started = (id: string) => {
    const here = !!panel.current;
    props.onTurn({ fix: id });
    if (here) props.onSession(id);
  };
  const [error, setError] = useState<string>();
  const start = () =>
    act(async () => {
      setError(undefined);
      if (!(await props.confirm())) return undefined;
      const { project, checkout, runsWith } = conversation;
      // A linked checkout is already held by this session. Hand the approved task back to it.
      if (checkout) {
        const sent = await call('sessions.send', { id: conversation.session, prompt: task });
        if (!sent.ok) {
          setError(sent.error.message);
          return undefined;
        }
        started(conversation.session);
        return warningOf(sent.data);
      }
      const opened = await call('sessions.open', {
        project,
        worktree: true,
        agent: runsWith.agent || undefined,
        model: runsWith.model || undefined,
        goal: task,
      });
      if (!opened.ok) {
        setError(opened.error.message);
        return undefined;
      }
      started(opened.data.id);
      return warningOf(opened.data);
    });
  return (
    <section
      ref={panel}
      aria-label={tests ? 'Test task' : 'Fix task'}
      className="grid gap-2 rounded-lg border bg-panel p-3"
    >
      <Label htmlFor={`api-fix-${turn.id}`}>{tests ? 'Test task' : 'Fix task'}</Label>
      <Textarea
        id={`api-fix-${turn.id}`}
        rows={5}
        value={task}
        disabled={acting}
        onChange={(event) => setTask(event.target.value)}
      />
      <ErrorLine>{error}</ErrorLine>
      <div className="flex flex-wrap items-center gap-3">
        <Button type="button" size="sm" disabled={acting || !task.trim()} onClick={start}>
          {conversation.checkout
            ? acting
              ? 'Sending...'
              : tests
                ? 'Send tests to this session'
                : 'Send fix to this session'
            : acting
              ? 'Starting...'
              : tests
                ? 'Start test session'
                : 'Start fix session'}
        </Button>
        <span className="text-muted-foreground text-xs">
          {conversation.checkout
            ? 'The investigation session will work in this checkout.'
            : 'Runs in a new worktree.'}
          {tests && ' Repository code runs only after you approve it here.'}
        </span>
      </div>
    </section>
  );
}
