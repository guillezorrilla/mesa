import type { TreeRow } from '@mesa/core';
import { AGENT_LABELS, type ApiRequest, projectLabel } from '@mesa/core/browser';
import { Square } from 'lucide-react';
import { TextLink } from '@/components/controls/TextLink';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Notice } from '@/components/status/Notice';
import { Working } from '@/components/status/Working';
import { MarkdownView } from '@/components/text/MarkdownView';
import { PROSE } from '@/components/text/prose';
import { Button } from '@/components/ui/button';
import { useInterrupt } from '@/features/sessions/chat/composer/useInterrupt';
import { StateBadge } from '@/features/sessions/state/StateBadge';
import { AttachmentPreview } from './AttachmentsField';
import { MessageText } from './MessagePreview';
import { ProposalPanel } from './ProposalPanel';
import type { Conversation, Turn } from './threads';
import { answerOf } from './useAsk';
import { type OpenEvidence, useEvidence } from './useEvidence';

type Props = {
  conversation: Conversation;
  row?: TreeRow;
  request?: ApiRequest;
  onRequest: (request: ApiRequest) => void;
  onTurn: (turn: string, patch: Partial<Turn>) => void;
  onSession: (id: string) => void;
  onFile: OpenEvidence;
};

/** A session asked from this exchange: each question with its context then, and the answers. */
export function ConversationPanel(props: Props) {
  const { conversation, row, onSession } = props;
  const { session, project, runsWith, turns } = conversation;
  const { working, stopping, stop } = useInterrupt(row);
  const state = row?.lastState.state;
  const waits = state === 'waiting-permission' || state === 'waiting-question';
  return (
    <section aria-label="Conversation" className="grid gap-3">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="mr-auto text-muted-foreground">
          {runsWith.agent && AGENT_LABELS[runsWith.agent]} in {projectLabel(project)}
        </span>
        {state && <StateBadge state={state} />}
        {working && (
          <Button type="button" size="sm" variant="outline" disabled={stopping} onClick={stop}>
            <Square />
            {stopping ? 'Stopping...' : 'Stop'}
          </Button>
        )}
        <Button type="button" size="sm" variant="outline" onClick={() => onSession(session)}>
          Open session
        </Button>
      </div>
      {waits && (
        <Notice
          tone="warning"
          title={
            state === 'waiting-permission'
              ? 'The agent asks for permission'
              : 'The agent asks a question'
          }
        >
          Open the session to answer it. This conversation stays here.
        </Notice>
      )}
      {turns.map((turn, index) => (
        <TurnView
          key={turn.id}
          {...props}
          turn={turn}
          answer={index === turns.length - 1 ? answerOf(turn, row) : turn.reply}
          last={index === turns.length - 1}
          busy={!row || state === 'working' || state === 'queued'}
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
  onTurn,
  ...props
}: Props & { turn: Turn; answer?: string; last: boolean; busy: boolean }) {
  const follow = useEvidence(props.conversation, props.onFile);
  return (
    <article className="grid gap-2 border-t pt-3">
      <p className="whitespace-pre-wrap font-medium text-sm [overflow-wrap:anywhere]">
        {turn.question}
      </p>
      <FoldGroup name="Context sent" count={turn.attachments.length} folded>
        {turn.attachments.length ? (
          <ul className="grid gap-1.5">
            {turn.attachments.map((each) => (
              <AttachmentPreview key={each.kind} attachment={each} />
            ))}
          </ul>
        ) : (
          <p className="text-muted-foreground text-xs">Only the question was sent.</p>
        )}
      </FoldGroup>
      <FoldGroup name="Full message" folded>
        <div className="rounded-lg border bg-panel p-1.5">
          <MessageText>{turn.prompt}</MessageText>
        </div>
      </FoldGroup>
      {answer ? (
        <>
          <div className={`${PROSE} select-text`}>
            <MarkdownView
              text={answer}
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
          {last && (
            <ProposalPanel
              {...props}
              turn={turn}
              answer={answer}
              onTurn={(patch) => onTurn(turn.id, patch)}
            />
          )}
        </>
      ) : last && busy ? (
        <Working>Waiting for the answer...</Working>
      ) : (
        <p className="text-muted-foreground text-xs">
          No finished answer. Open the session to see where it stopped.
        </p>
      )}
    </article>
  );
}
