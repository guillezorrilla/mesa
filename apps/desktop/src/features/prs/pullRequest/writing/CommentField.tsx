import type { PrDetail } from '@mesa/core';
import { MessageSquare, Sparkles } from 'lucide-react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Button } from '@/components/ui/button';
import { lineLabel } from '@/features/git/diff/notes/lineLabel';
import { endsOf } from '@/features/git/diff/notes/useLinePick';
import type { LinesPlace } from '@/lib/client/projects/prs';
import { ReviewAgentItems } from '../asking/ReviewAgentItems';
import type { PrAsks } from '../asking/usePrAsks';
import { hasMoved } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { SinceField } from './SinceField';
import type { LineComment, PrWriting } from './usePrWriting';
import { useSave } from './useSave';
import { WritingField } from './WritingField';

/** A new comment on lines of a file, or a question to the agent about them. */
export function CommentField(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'draft'>;
  writing: PrWriting;
  asks: Pick<PrAsks, 'who' | 'ask' | 'agents'>;
  comment: LineComment;
  /** It is on no line shown, so it says its own place. */
  placed?: boolean;
  /** Another plus is at hand, for more lines. */
  hint?: boolean;
  /** Its line is one of the changes since my review. */
  since?: boolean;
}) {
  const { pr, writing, asks, comment } = props;
  const { id, path, side, head } = comment;
  const { first, last } = endsOf(comment);
  const lines = lineLabel(first, last, side);
  const place: LinesPlace = { path, line: last, side, ...(last > first ? { from: first } : {}) };
  const { busy, clear } = useSave(pr, id);
  // Until the project's agent is read, it is a comment.
  const who = comment.ask ? asks.who : undefined;
  const field = {
    pr,
    id,
    label: props.placed ? `${path}, ${lines.toLowerCase()}` : lines,
    choice: asks.who && (
      <SegmentedControl
        label="What this is"
        options={[
          [
            'comment',
            <>
              <MessageSquare aria-hidden />
              Comment
            </>,
          ],
          [
            'ask',
            <>
              <Sparkles aria-hidden />
              {`Ask ${asks.who}`}
            </>,
          ],
        ]}
        value={who ? 'ask' : 'comment'}
        disabled={busy}
        onChange={(to) => {
          clear();
          writing.setAsk(id, to === 'ask');
        }}
      />
    ),
    initial: comment.initial,
    focus: writing.fresh === id,
    onClose: () => writing.close(id),
    onAway: () => writing.putAway(id),
    ...(who
      ? {
          name: `Ask about ${lines.toLowerCase()}`,
          placeholder: 'What do you want to know about this code?',
          save: busy ? 'Asking' : `Ask ${who}`,
          saveMenu: <ReviewAgentItems agents={asks.agents} />,
          hint: busy
            ? `${who} is reading the code. This can take a minute.`
            : 'Only you see the answer',
          onSave: (text: string, stopped: AbortSignal) => asks.ask(place, text, stopped),
          stops: true,
        }
      : {
          name: `Comment on ${lines.toLowerCase()}`,
          placeholder: `A comment for ${pr.author}`,
          save: 'Add draft',
          hint: props.hint ? 'Shift and another plus for several lines' : undefined,
          onSave: (text: string) => props.acts.draft(place, text),
        }),
  };
  // After a push the same number may be another line, which only the person can tell.
  if (hasMoved(head, pr.headSha))
    return (
      <WritingField
        {...field}
        refused={
          <>
            The branch changed since you began this, so {lines.toLowerCase()} may be other code now.{' '}
            <Button
              size="xs"
              variant="outline"
              className="text-foreground"
              onClick={() => writing.comment(path, comment, { id })}
            >
              Keep it here
            </Button>
          </>
        }
      />
    );
  return props.since && !who ? (
    <SinceField {...field} place={place} />
  ) : (
    <WritingField {...field} />
  );
}
