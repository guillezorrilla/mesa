import type { PrDetail } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { lineLabel } from '@/features/git/diff/notes/lineLabel';
import { endsOf } from '@/features/git/diff/notes/useLinePick';
import type { LinesPlace } from '@/lib/client/projects/prs';
import type { PrActs } from '../usePrActs';
import { SinceField } from './SinceField';
import type { LineComment, PrWriting } from './usePrWriting';
import { WritingField } from './WritingField';

/** A new comment on lines of a file. */
export function CommentField(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'draft'>;
  writing: PrWriting;
  comment: LineComment;
  /** It is on no line shown, so it says its own place. */
  placed?: boolean;
  /** Another plus is at hand, for more lines. */
  hint?: boolean;
  /** Its line is one of the changes since my review. */
  since?: boolean;
}) {
  const { pr, writing, comment } = props;
  const { id, path, side, head } = comment;
  const { first, last } = endsOf(comment);
  const lines = lineLabel(first, last, side);
  const place: LinesPlace = { path, line: last, side, ...(last > first ? { from: first } : {}) };
  const field = {
    pr,
    id,
    name: `Comment on ${lines.toLowerCase()}`,
    label: props.placed ? `${path}, ${lines.toLowerCase()}` : lines,
    placeholder: `A comment for ${pr.author}`,
    save: 'Add draft',
    hint: props.hint ? 'Shift and another plus for several lines' : undefined,
    focus: writing.fresh === id,
    onSave: (text: string) => props.acts.draft(place, text),
    onClose: () => writing.close(id),
  };
  // After a push the same number may be another line, which only the person can tell.
  if (head && pr.headSha && head !== pr.headSha)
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
              onClick={() => writing.comment(path, comment)}
            >
              Keep it here
            </Button>
          </>
        }
      />
    );
  return props.since ? <SinceField {...field} place={place} /> : <WritingField {...field} />;
}
