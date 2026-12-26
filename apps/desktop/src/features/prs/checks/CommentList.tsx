import type { PrComment } from '@mesa/core';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { CommentCard } from './CommentCard';
import type { SendToAgent } from './useSendToAgent';

const WHO = [
  ['all', 'All'],
  ['humans', 'Humans'],
  ['bots', 'Bots'],
] as const;
type Who = (typeof WHO)[number][0];

/** Every comment on the pull request, a person's or a bot's: the open ones first, then the resolved. */
export function CommentList(props: {
  comments: readonly PrComment[];
  agent: SendToAgent;
  onOpenFile: (path: string, line?: number) => void;
}) {
  const [who, setWho] = useState<Who>('all');
  const shown = props.comments.filter(({ bot }) => who === 'all' || bot === (who === 'bots'));
  const open = shown.filter(({ resolved }) => !resolved);
  const resolved = shown.filter((comment) => comment.resolved);
  const cards = (list: typeof shown) => (
    <ul className="grid grid-cols-[minmax(0,1fr)] gap-2">
      {list.map((comment) => (
        <CommentCard
          key={comment.id}
          comment={comment}
          agent={props.agent}
          onOpenFile={props.onOpenFile}
        />
      ))}
    </ul>
  );
  return (
    <section
      aria-label="Comments"
      className="grid grid-cols-[minmax(0,1fr)] gap-2 border-t px-3 py-3"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="font-medium text-sm">
          Comments{' '}
          <span className="font-normal text-muted-foreground text-xs tabular-nums">
            {props.comments.length}
          </span>
        </h3>
        <SegmentedControl label="Whose comments" options={WHO} value={who} onChange={setWho} />
      </div>
      {!shown.length && (
        <Muted size="xs">
          {who === 'all'
            ? 'No comments yet.'
            : `No comments from ${who === 'bots' ? 'bots' : 'people'}.`}
        </Muted>
      )}
      {open.length > 0 && (
        <FoldGroup name="Needs review" count={open.length}>
          {cards(open)}
        </FoldGroup>
      )}
      {resolved.length > 0 && (
        <FoldGroup name="Resolved" count={resolved.length} folded>
          {cards(resolved)}
        </FoldGroup>
      )}
    </section>
  );
}
