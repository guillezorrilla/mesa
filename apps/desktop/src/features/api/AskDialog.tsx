import {
  type ApiAskKind,
  type ApiRequest,
  inTurn,
  sessionTitle,
  WAITING_STATES,
} from '@mesa/core/browser';
import {
  FlaskConical,
  type LucideIcon,
  MessageCircle,
  Plus,
  Search,
  SendHorizontal,
  Sparkles,
  X,
} from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { useKeptEdge } from '@/components/layout/useKeptEdge';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { useOpenFile } from '@/features/files/useOpenFile';
import { PromptCard } from '@/features/sessions/answer/PromptCard';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useSidePlace } from '@/lib/window/side/SideContext';
import { AskComposer } from './ask/AskComposer';
import { ChatTabs } from './ask/ChatTabs';
import { ConversationPanel } from './ask/ConversationPanel';
import { CoveragePanel } from './ask/CoveragePanel';
import { FixInCode } from './ask/FixInCode';
import { FollowUpActions } from './ask/FollowUpActions';
import { changeTurn } from './ask/threads';
import { type AskProps, useAsk } from './ask/useAsk';
import type { OpenEvidence } from './ask/useEvidence';

import './ask/drawer.css';

const kinds: [ApiAskKind, string, LucideIcon][] = [
  ['ask', 'Ask', MessageCircle],
  ['investigate', 'Investigate', Search],
  ['tests', 'Suggest tests', FlaskConical],
];

/** Questions about the open exchange, each answered by a real Mesa session kept with it. */
export function AskDialog(
  props: AskProps & {
    room?: number;
    onRequest: (request: ApiRequest) => void;
    onSession: (id: string) => void;
    onFile: OpenEvidence;
    close: () => void;
  },
) {
  const { thread, change, room = 1200, request, close } = props;
  const s = useAsk(props);
  const active = s.active;
  const { width, handle } = useKeptEdge({
    name: 'api-ask-width',
    label: 'Resize Ask AI',
    edge: 'left',
    bounds: {
      min: 320,
      initial: Math.max(320, Math.min(840, Math.round(room / 3))),
      max: 840,
      step: 24,
    },
    keep: 540,
  });
  const openFile = useOpenFile();
  const apart = !!useSidePlace()?.window;
  // Closed first: the studio is kept hidden behind the session, and shows the exchange on return.
  // In its own window it stays in view beside the session.
  const leave = (go: () => void) => {
    if (!apart) close();
    go();
  };
  const openSession = (id: string) => leave(() => props.onSession(id));
  const last = active?.turns.at(-1);
  const earlier = thread.conversations.filter((each) => each !== s.active);
  // In-memory exchanges disappear on restart. Keep their sessions reachable here.
  // Beside a conversation, only the ones still going, as a closed chat's may be.
  const others = props.sessions.filter(
    (row) =>
      row.managed &&
      row.apiAsk &&
      !props.sessionsHere.has(row.id) &&
      (!active || inTurn(row) || WAITING_STATES.has(row.lastState.state)),
  );
  const goal = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const previous = document.activeElement;
    goal.current?.focus();
    return () => {
      if (previous instanceof HTMLElement) previous.focus();
    };
  }, []);
  return (
    <aside
      aria-label="Ask AI"
      data-testid="api-ask"
      style={{ width: Math.max(320, Math.min(room - handle.keep, width)) }}
      className="api-ask-drawer relative flex min-h-0 min-w-0 flex-col overflow-y-auto border-l bg-panel text-[13px] [overflow-wrap:anywhere]"
      onKeyDown={(event) => {
        if (
          event.key === 'Escape' &&
          !event.defaultPrevented &&
          !event.nativeEvent.isComposing &&
          event.currentTarget.contains(event.target as Node) &&
          !s.acting
        ) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <ResizeHandle {...handle} />
      <header className="flex h-11 shrink-0 items-center gap-2 border-b px-2 pl-4">
        <Sparkles className="size-4" aria-hidden />
        <h2 className="mr-auto font-medium text-sm">Ask AI</h2>
        <Button
          size="icon-sm"
          variant="ghost"
          title="New conversation"
          disabled={s.acting}
          onClick={() => props.addChat()}
        >
          <Plus />
          <span className="sr-only">New conversation</span>
        </Button>
        <Button size="icon-sm" variant="ghost" title="Close" disabled={s.acting} onClick={close}>
          <X />
          <span className="sr-only">Close</span>
        </Button>
      </header>
      <ChatTabs {...props} />
      {!s.active && (
        <div className="grid shrink-0 grid-cols-[minmax(0,1fr)] gap-1 border-b p-2">
          {s.needsProject && (
            <p role="status" className="px-2 text-sm">
              Choose the project containing the code to continue.
            </p>
          )}
          <ProjectField {...s.project} compact general disabled={s.acting} />
          {s.checkout && (
            <SegmentedControl
              label="Session checkout"
              options={[
                ['source', 'Source checkout'],
                ['main', 'Main checkout'],
              ]}
              {...s.checkout}
              disabled={s.acting}
              className="flex-wrap"
            />
          )}
        </div>
      )}
      <div className="grid min-h-32 flex-1 grid-cols-[minmax(0,1fr)] content-start gap-3 overflow-auto p-4">
        {!s.active && request && (
          <div className="grid gap-2">
            <h3 className="font-semibold text-base">{request.name}</h3>
            {s.kind === 'ask' && (
              <>
                <p className="mb-2 text-muted-foreground">
                  Ask about the draft, its tests or the latest response.
                </p>
                {s.attached('request') && !s.question.trim() && (
                  <Button
                    variant="ghost"
                    className="justify-start font-normal text-[13px]"
                    disabled={s.acting}
                    onClick={() => {
                      s.write('Explain this request.');
                      goal.current?.focus();
                    }}
                  >
                    <SendHorizontal className="text-state-working" />
                    Explain this request
                  </Button>
                )}
                {s.attached('response') && (
                  <Button
                    variant="ghost"
                    className="justify-start font-normal text-[13px]"
                    disabled={s.acting}
                    onClick={() => change(() => ({ kind: 'investigate' }))}
                  >
                    <Search className="text-state-working" />
                    Investigate response
                  </Button>
                )}
                {s.attached('request') && (
                  <Button
                    variant="ghost"
                    className="justify-start font-normal text-[13px]"
                    disabled={s.acting}
                    onClick={() => change(() => ({ kind: 'tests' }))}
                  >
                    <FlaskConical className="text-state-working" />
                    Generate tests
                  </Button>
                )}
              </>
            )}
          </div>
        )}
        {earlier.length > 0 && (
          <FoldGroup name="Earlier conversations" count={earlier.length} folded={!!s.active}>
            <ul className="grid gap-1">
              {earlier.map((each) => (
                <li key={each.session} className="flex items-center gap-2 text-sm">
                  <span className="min-w-0 flex-1 truncate">{each.turns[0]?.question}</span>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    disabled={s.acting}
                    onClick={() => change(() => ({ active: each.session }))}
                  >
                    Continue
                  </Button>
                </li>
              ))}
            </ul>
          </FoldGroup>
        )}
        {others.length > 0 && (
          <FoldGroup name="Other Ask AI conversations" count={others.length} folded>
            <ul className="grid gap-2">
              {others.map((row) => (
                <li key={row.id} className="grid min-w-0 gap-1 border-b py-2">
                  <span className="truncate text-sm" title={sessionTitle(row)}>
                    {sessionTitle(row)}
                  </span>
                  <div className="flex flex-wrap gap-1">
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={s.acting}
                      onClick={() => openSession(row.id)}
                    >
                      Open session
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={s.acting}
                      onClick={() => s.move(row.id, openSession)}
                    >
                      Move to Sessions
                    </Button>
                  </div>
                </li>
              ))}
            </ul>
          </FoldGroup>
        )}
        {props.sent && (
          <p className="text-muted-foreground text-xs">
            The draft changed. This question uses the original exchange and excludes your edits.
          </p>
        )}
        {s.earlierExchange && (
          <p role="status" className="text-muted-foreground text-xs">
            This answer is from an earlier send. Your next question uses the current exchange.
          </p>
        )}
        {active && (
          <ConversationPanel
            earlierExchange={s.earlierExchange}
            sessions={props.sessions}
            key={active.session}
            conversation={active}
            row={s.row}
            request={props.sent && !active.turns.at(-1)?.applied ? undefined : request}
            onRequest={props.onRequest}
            onTurn={(turn, patch) =>
              change((now) => changeTurn(now, s.active?.session ?? '', turn, patch))
            }
            onSession={openSession}
            onMove={
              s.row?.managed && s.row.apiAsk ? () => s.move(active.session, openSession) : undefined
            }
            moving={s.acting}
            onFile={(project, file) => leave(() => props.onFile(project, file))}
            next={(proposed) =>
              request &&
              last && (
                <FollowUpActions
                  canEdit={s.canEditRequest}
                  disabled={s.acting || s.waits || s.working}
                  choose={(kind) => {
                    if (s.general && kind !== 'request') props.addChat(kind);
                    else change(() => ({ kind }));
                    goal.current?.focus();
                  }}
                >
                  {!last.fix && !proposed && (
                    <FixInCode
                      {...props}
                      ask={s}
                      conversation={active}
                      onTurn={(patch) =>
                        change((now) => changeTurn(now, active.session, last.id, patch))
                      }
                      onSession={openSession}
                    />
                  )}
                </FollowUpActions>
              )
            }
          />
        )}
        {s.kind === 'tests' && s.preview && (
          <CoveragePanel
            coverage={s.preview.coverage}
            question={s.question}
            write={s.write}
            disabled={s.acting}
            open={(path, line) =>
              void openFile(
                s.project.value,
                { path, line, checkout: s.preview?.coverage?.checkout ?? s.message.code.checkout },
                {},
                (file) => leave(() => props.onFile(s.project.value, file)),
              )
            }
          />
        )}
        {s.kind === 'investigate' && s.general && !s.active && !s.needsProject && (
          <p className="text-muted-foreground text-xs">
            Choose a project to trace the handler, validator and tests.
          </p>
        )}
      </div>
      {active && s.waits && s.row?.managed ? (
        <div className="max-h-[65%] shrink-0 overflow-auto">
          <PromptCard
            quiet
            row={s.row}
            className="m-3 min-w-0 grid-cols-[minmax(0,1fr)]"
            onTerminal={() => leave(() => props.onSession(active.session))}
          />
        </div>
      ) : (
        <>
          {request && (s.active || s.kind !== 'ask') && (
            <fieldset
              aria-label="Question type"
              className="flex min-w-0 shrink-0 flex-wrap gap-1.5 px-3 py-2"
            >
              {kinds.map(([kind, label, Icon]) => (
                <Button
                  key={kind}
                  type="button"
                  size="sm"
                  variant="outline"
                  className="text-xs has-[>svg]:px-2"
                  aria-pressed={kind === s.kind}
                  disabled={s.acting}
                  onClick={() => change(() => ({ kind }))}
                >
                  <Icon aria-hidden="true" />
                  {label}
                </Button>
              ))}
            </fieldset>
          )}
          <AskComposer s={s} goal={goal} requestName={props.sent ? undefined : request?.name} />
        </>
      )}
    </aside>
  );
}
