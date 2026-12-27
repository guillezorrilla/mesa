import type { SourceReview } from '@mesa/core';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { SourceExcerpt } from '../SourceExcerpt';
import { useSourceReview } from './useSourceReview';

const headings = {
  changed: 'Cited passage changed',
  missing: 'Cited passage missing',
  unknown: 'Source inaccessible',
  contradiction: 'Possible contradiction',
};

export function SourceReviewPanel({
  review,
  onSelect,
  done,
}: {
  review: SourceReview;
  onSelect: (path: string) => void;
  done: (receipt?: string) => Promise<void>;
}) {
  const { choice, choose, submit, error, busy } = useSourceReview(review, done);
  const labels = {
    confirm: review.other ? 'Keep both' : 'Confirm decision',
    dismiss: 'Dismiss',
    supersede: 'Supersede',
  };
  const preview =
    choice === 'supersede'
      ? 'Only the replacement stays in normal search. Both versions remain readable.'
      : choice === 'dismiss'
        ? 'Hide this warning for the same evidence. Both the note and its citations stay as written.'
        : review.other
          ? 'Keep both decisions current. Record the review and hide this warning for the same evidence.'
          : 'Keep the decision and its evidence as written. Record this review and hide the warning for this evidence.';
  const link = (path: string) => (
    <Button
      variant="link"
      className="h-auto max-w-full whitespace-normal break-all p-0 text-left text-xs"
      onClick={() => onSelect(path)}
    >
      {path}
    </Button>
  );
  return (
    <article className="space-y-2 border-t pt-3 text-sm">
      <h4 className="font-medium">
        {headings[review.reason]}{' '}
        <span className="text-xs text-muted-foreground"> / {review.project}</span>
      </h4>
      {link(review.path)}
      <p className="whitespace-pre-wrap [overflow-wrap:anywhere]">{review.statement}</p>
      <div className="grid gap-4 md:grid-cols-2">
        {review.before && (
          <div className="min-w-0 space-y-1">
            <Muted size="xs">Cited revision</Muted>
            <SourceExcerpt source={review.before} onSelect={onSelect} />
          </div>
        )}
        <div className="min-w-0 space-y-1">
          {review.other ? (
            <>
              {link(review.other)}
              <p className="whitespace-pre-wrap [overflow-wrap:anywhere]">
                {review.otherStatement}
              </p>
            </>
          ) : (
            <Muted size="xs">Latest check</Muted>
          )}
          <SourceExcerpt source={review.after} onSelect={onSelect} />
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        {(['confirm', 'dismiss', 'supersede'] as const).map((action) => (
          <Button
            key={action}
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() => choose(action)}
          >
            {labels[action]}
          </Button>
        ))}
      </div>
      {choice && (
        <ActionDialog
          testId="source-review"
          size="medium"
          title={labels[choice]}
          description={preview}
          submit={{
            testId: 'source-review-submit',
            label: busy ? 'Saving...' : labels[choice],
            disabled: busy,
          }}
          onSubmit={submit}
          onCancel={() => choose()}
          error={error}
        >
          <div className="space-y-3">
            <p className="break-all text-sm">{review.path}</p>
            {review.other && <p className="break-all text-sm">{review.other}</p>}
            {choice === 'supersede' &&
              (review.other ? (
                <NativeSelect required name="by" aria-label="Decision to keep" defaultValue="">
                  <option value="">Choose which decision stays current</option>
                  <option value={review.path}>{review.statement}</option>
                  <option value={review.other}>{review.otherStatement}</option>
                </NativeSelect>
              ) : (
                <>
                  <Label className="flex-col items-stretch">
                    New title
                    <Input name="title" required />
                  </Label>
                  <Label className="flex-col items-stretch">
                    Decision
                    <Textarea name="decision" required />
                  </Label>
                  <Label className="flex-col items-stretch">
                    Rationale
                    <Textarea name="rationale" required />
                  </Label>
                </>
              ))}
          </div>
        </ActionDialog>
      )}
    </article>
  );
}
