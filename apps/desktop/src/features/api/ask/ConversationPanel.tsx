import type { TreeRow } from '@mesa/core';
import {
  AGENT_LABELS,
  type ApiRequest,
  GENERAL_PROJECT,
  inTurn,
  projectLabel,
} from '@mesa/core/browser';
import { Square } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';
import { TextLink } from '@/components/controls/TextLink';
import { AgentMark } from '@/components/figures/AgentMark';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Working } from '@/components/status/Working';
import { MarkdownView } from '@/components/text/MarkdownView';
import { PROSE } from '@/components/text/prose';
import { Button } from '@/components/ui/button';
import { useInterrupt } from '@/features/sessions/chat/composer/useInterrupt';
import { AttachmentPreview, ReusedContext } from './AttachmentsField';
import { MessageText } from './MessagePreview';
import { ProposalPanel } from './ProposalPanel';
import type { Conversation, Turn } from './threads';
import { type OpenEvidence, useEvidence } from './useEvidence';
import { useProposal } from './useProposal';

type Props = {
  conversation: Conversation;
  earlierExchange: boolean;
  sessions: readonly TreeRow[];
  row?: TreeRow;
  request?: ApiRequest;
  onRequest: (request: ApiRequest) => void;
  onTurn: (turn: string, patch: Partial<Turn>) => void;
  onSession: (id: string) => void;
  onMove?: () => void;
  moving?: boolean;
  onFile: OpenEvidence;
  /** What can follow the last answer, given whether it proposes a fix or test to start here. */
  next: (proposed: boolean) => ReactNode;
};

/** A session asked from this exchange: each question with its context then, and the answers. */
export function ConversationPanel(props: Props) {
  const { conversation, row, onSession } = props;
  const { session, project, turns } = conversation;
  const { working, stopping, stop } = useInterrupt(row);
  const state = row?.lastState.state;
  const asked = turns.at(-1);
  const interrupt = async () => {
    if ((await stop()) && asked && !asked.reply) props.onTurn(asked.id, { stopped: true });
  };
  const waits = state === 'waiting-permission' || state === 'waiting-question';
  return (
    <section aria-label="Conversation" className="grid gap-3">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="mr-auto text-muted-foreground">{projectLabel(project)}</span>
        {working && (
          <Button type="button" size="sm" variant="outline" disabled={stopping} onClick={interrupt}>
            <Square />
            {stopping ? 'Stopping...' : 'Stop'}
          </Button>
        )}
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={props.moving}
          onClick={props.onMove ?? (() => onSession(session))}
        >
          {props.onMove ? 'Move to Sessions' : 'Open session'}
        </Button>
      </div>
      {!row && (
        <p role="status" className="text-muted-foreground text-xs">
          Waiting for session status. If this continues, open the session or start a new
          conversation.
        </p>
      )}
      {turns.map((turn, index) => (
        <TurnView
          key={turn.id}
          {...props}
          turn={turn}
          answer={turn.stopped ? undefined : turn.reply}
          last={index === turns.length - 1}
          waits={waits}
          busy={!!row && (inTurn(row) || state === 'queued')}
        />
      ))}
    </section>
  );
}

function TurnView({
  turn,
  answer,
  last,
  busy,
  waits,
  onTurn,
  ...props
}: Props & { turn: Turn; answer?: string; last: boolean; waits: boolean; busy: boolean }) {
  const follow = useEvidence(props.conversation, props.onFile);
  const { agent } = props.conversation.runsWith;
  const general = props.conversation.project === GENERAL_PROJECT;
  const read = useProposal(
    { ...props.conversation, general },
    turn,
    last && !props.earlierExchange ? answer : undefined,
    turn.applied ? undefined : props.request,
  );
  const proposal = read?.data?.kind;
  const answered = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (last && answer) answered.current?.scrollIntoView?.({ block: 'start' });
  }, [last, answer]);
  const rendered =
    !turn.applied && (proposal === 'request' || (proposal === 'fix' && !general && !turn.fix));
  return (
    <article className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2 pt-3">
      <p className="max-w-[95%] justify-self-end whitespace-pre-wrap rounded-xl bg-picked px-3 py-2 [overflow-wrap:anywhere]">
        {turn.question}
      </p>
      <FoldGroup
        name="Context sent"
        count={turn.attachments.length}
        folded
        className="[&>div:first-child]:justify-end"
      >
        <ReusedContext parts={turn.reused} />
        {turn.attachments.length || turn.reused.length ? (
          <ul className="grid gap-1.5">
            {[...turn.attachments, ...turn.reused].map((each) => (
              <AttachmentPreview key={each.kind} attachment={each} />
            ))}
          </ul>
        ) : (
          <p className="text-muted-foreground text-xs">Only the question was sent.</p>
        )}
        <FoldGroup name="Full message" folded>
          <div className="rounded-lg border bg-panel p-1.5">
            <MessageText>{turn.prompt}</MessageText>
          </div>
        </FoldGroup>
      </FoldGroup>
      {agent && (
        <div ref={answered} className="mt-2 flex items-center gap-2 font-medium">
          <AgentMark agent={agent} />
          {AGENT_LABELS[agent]}
        </div>
      )}
      {answer ? (
        <>
          <div className={`${PROSE} select-text`}>
            <MarkdownView
              text={answer}
              wrap
              block={(code, language) =>
                rendered &&
                language === `mesa-${proposal}` &&
                answer.trimEnd().endsWith([language, code, '```'].join('\n')) ? (
                  <span hidden />
                ) : (
                  // Sentences, not code: they wrap.
                  language === 'mesa-fix' && (
                    <p className="whitespace-pre-wrap rounded-lg border bg-muted/40 p-3">{code}</p>
                  )
                )
              }
              link={(href, children) =>
                /^https?:/i.test(href) ? (
                  <TextLink href={href}>{children}</TextLink>
                ) : (
                  <TextLink href={href} onOpen={() => follow(href)}>
                    {children}
                  </TextLink>
                )
              }
            />
          </div>
          {(turn.fix || (last && !props.earlierExchange)) && (
            <ProposalPanel
              {...props}
              fixRow={turn.fix ? props.sessions.find((item) => item.id === turn.fix) : undefined}
              turn={turn}
              read={read}
              onTurn={(patch) => onTurn(turn.id, patch)}
            />
          )}
          {last && !props.earlierExchange && props.next(proposal === 'fix' && !general)}
        </>
      ) : turn.stopped ? (
        <p className="text-muted-foreground text-xs">
          You stopped this answer. Ask again to retry with the same context.
        </p>
      ) : last && (waits || !props.row) ? null : last && busy ? (
        <Working>Waiting for the answer...</Working>
      ) : (
        <p className="text-muted-foreground text-xs">
          No final answer yet. Open the session to see the latest activity.
        </p>
      )}
    </article>
  );
}
