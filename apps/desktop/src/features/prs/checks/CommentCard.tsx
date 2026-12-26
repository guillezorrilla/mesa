import type { PrComment } from '@mesa/core';
import { commentPlace } from '@mesa/core/browser';
import { Check, ExternalLink as ExternalIcon } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { FoldedText } from '@/components/text/FoldedText';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import type { SendToAgent } from './useSendToAgent';

/** One comment with the answers to it, its place in the code, and Queue, which sends it to the agent. */
export function CommentCard(props: {
  comment: PrComment;
  agent: SendToAgent;
  onOpenFile: (path: string, line?: number) => void;
}) {
  const { comment, agent } = props;
  const { path, line } = comment;
  const what = { comment: comment.id };
  const place = path && commentPlace({ path, line });
  return (
    <li
      data-comment={comment.id}
      className="grid grid-cols-[minmax(0,1fr)] gap-1.5 rounded-lg border bg-card p-3 text-sm"
    >
      <div className="flex min-h-8 items-center gap-2">
        <Writer {...comment} />
        <span className="ml-auto flex shrink-0 items-center gap-1">
          {comment.url && (
            <ExternalLink
              href={comment.url}
              className="rounded-sm p-1 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/80"
            >
              <ExternalIcon aria-label="Open the comment" className="size-3.5" />
            </ExternalLink>
          )}
          {agent.sent(what) ? (
            <span className="flex items-center gap-1 text-state-idle text-xs">
              <Check aria-hidden className="size-3.5" /> Queued
            </span>
          ) : (
            !comment.resolved && (
              <Button
                size="sm"
                variant="outline"
                title="Send it to the session's agent"
                disabled={agent.acting}
                onClick={() => void agent.send(what)}
              >
                Queue
              </Button>
            )
          )}
        </span>
      </div>
      {place && (
        <button
          type="button"
          title={place}
          className="justify-self-start break-all rounded-sm text-left font-mono text-primary text-xs outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/80"
          onClick={() => props.onOpenFile(path, line ?? undefined)}
        >
          {place}
        </button>
      )}
      <Words text={comment.body} />
      {comment.replies.map((reply, index) => (
        <div
          // biome-ignore lint/suspicious/noArrayIndexKey: a thread's answers, in order.
          key={index}
          className="grid grid-cols-[minmax(0,1fr)] gap-1 border-t pt-2"
        >
          <div className="flex items-center gap-2">
            <Writer {...reply} />
          </div>
          <Words text={reply.body} />
        </div>
      ))}
    </li>
  );
}

function Writer(props: { author: string; bot: boolean }) {
  return (
    <>
      <PersonAvatar name={props.author} />
      <span className="min-w-0 truncate font-medium" title={props.author}>
        {props.author}
      </span>
      {props.bot && <Badge variant="secondary">bot</Badge>}
    </>
  );
}

/** What someone wrote on the provider, as plain text. */
function Words(props: { text: string }) {
  const [all, setAll] = useState(false);
  return <FoldedText text={props.text.trim()} all={all} onAll={setAll} />;
}
