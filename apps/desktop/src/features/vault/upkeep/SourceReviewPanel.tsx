import type { SourceReview } from '@mesa/core';
import {
  BookOpen,
  Check,
  CircleHelp,
  FileDiff,
  FileMinus,
  Folder,
  GitCompare,
  History,
  Replace,
} from 'lucide-react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { changedWords } from '@/features/git/diff/lines/changedWords';
import { cn } from '@/lib/utils';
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
  pin,
  onSelect,
  done,
}: {
  review: SourceReview;
  pin: (review?: SourceReview) => void;
  onSelect: (path: string) => void;
  done: (receipt?: string) => Promise<void>;
}) {
  const { choice, choose, submit, error, busy } = useSourceReview(review, pin, done);
  const labels = {
    confirm: review.other ? 'Keep both' : 'Confirm decision',
    dismiss: 'Dismiss',
    supersede: 'Supersede',
  };
  const preview =
    choice === 'supersede'
      ? 'Only the replacement stays in normal search. Both versions remain readable.'
      : choice === 'dismiss'
        ? 'Hide this warning until the evidence changes. The decision and citations stay as written.'
        : review.other
          ? 'Keep both decisions current and clear this warning for the same evidence.'
          : 'Keep this decision current and record that you reviewed this evidence.';
  const { before, after, other } = review;
  const pair = !!other;
  const Icon = {
    changed: FileDiff,
    missing: FileMinus,
    unknown: CircleHelp,
    contradiction: GitCompare,
  }[review.reason];
  const marks =
    before && !before.unavailable && before.passage && after && !after.unavailable && after.passage
      ? changedWords(before.passage, after.passage)
      : undefined;
  const link = (path: string, title: string) => (
    <Button
      variant="link"
      title={path}
      className="h-8 max-w-full justify-start p-0 text-left text-base font-semibold underline decoration-border underline-offset-4 transition-colors hover:decoration-current"
      onClick={() => onSelect(path)}
    >
      <span className="truncate">{title || path}</span>
    </Button>
  );
  return (
    <article className="@container space-y-4 border-t py-5 text-sm">
      <header className="flex flex-wrap items-center justify-between gap-2">
        <h4 className="flex items-center gap-2 font-medium text-state-waiting">
          <Icon aria-hidden className="size-4" />
          {headings[review.reason]}
        </h4>
        <span className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
          <Folder aria-hidden className="size-3.5" />
          <span className="truncate">{review.project}</span>
        </span>
      </header>
      {!pair && (
        <div className="space-y-1">
          {link(review.path, review.title)}
          <p className="whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
            {review.statement}
          </p>
        </div>
      )}
      <div className="grid divide-y overflow-hidden rounded-md bg-panel @xl:grid-cols-2 @xl:divide-x @xl:divide-y-0">
        {([before, after] as const).map((source, i) => {
          const latest = i === 1;
          const path = latest && other ? other : review.path;
          const statement = latest ? review.otherStatement : review.statement;
          const repeated = pair && !!source && !source.unavailable && statement === source.passage;
          const RevisionIcon = latest ? BookOpen : History;
          return (
            <section
              key={latest ? 'after' : 'before'}
              className={cn(
                'min-w-0 space-y-2 p-4',
                !pair && latest && review.reason === 'changed'
                  ? 'bg-state-idle/5 [&_mark]:bg-state-idle/20'
                  : '[&_mark]:bg-state-waiting/20',
                '[&_mark]:px-0.5 [&_mark]:font-semibold',
              )}
            >
              {pair ? (
                <>
                  {link(path, latest ? (review.otherTitle ?? review.title) : review.title)}
                  {statement && !repeated && (
                    <p className="whitespace-pre-wrap font-medium [overflow-wrap:anywhere]">
                      {statement}
                    </p>
                  )}
                </>
              ) : (
                <h5 className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
                  <RevisionIcon aria-hidden className="size-3.5" />
                  {latest ? 'Latest check' : 'Cited revision'}
                </h5>
              )}
              <SourceExcerpt
                source={source}
                onSelect={onSelect}
                marks={latest ? marks?.right : marks?.left}
              />
            </section>
          );
        })}
      </div>
      <div className="grid grid-cols-2 items-center gap-2 @sm:flex">
        <Button
          size="sm"
          variant="ghost"
          className="text-muted-foreground transition-colors @sm:mr-auto"
          disabled={busy}
          onClick={() => choose('dismiss')}
        >
          Dismiss
        </Button>
        <Button
          size="sm"
          variant="outline"
          className="transition-colors"
          disabled={busy}
          onClick={() => choose('supersede')}
        >
          <Replace aria-hidden />
          Supersede
        </Button>
        <Button
          size="sm"
          className="col-span-2 transition-colors"
          disabled={busy}
          onClick={() => choose('confirm')}
        >
          <Check aria-hidden />
          {labels.confirm}
        </Button>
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
            <div className="space-y-2 rounded-md bg-panel p-4 text-sm [overflow-wrap:anywhere]">
              <p className="font-semibold">{review.title}</p>
              <p>{review.statement}</p>
              {review.other && <p className="border-t pt-2">{review.otherStatement}</p>}
            </div>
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
                    <Input name="title" defaultValue={review.title} required />
                  </Label>
                  <Label className="flex-col items-stretch">
                    Decision
                    <Textarea
                      name="decision"
                      placeholder="What should the decision say now?"
                      required
                    />
                  </Label>
                  <Label className="flex-col items-stretch">
                    Rationale
                    <Textarea
                      name="rationale"
                      placeholder="Why does this replace the earlier decision?"
                      required
                    />
                  </Label>
                </>
              ))}
          </div>
        </ActionDialog>
      )}
    </article>
  );
}
