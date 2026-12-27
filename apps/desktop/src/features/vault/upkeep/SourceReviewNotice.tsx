import { counted } from '@mesa/core/browser';
import { FileDiff } from 'lucide-react';
import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { useNavigate } from '@/lib/window/useNavigate';
import { SourceReviewPanel } from './SourceReviewPanel';
import { useSourceReviews } from './useSourceReviews';

/** A compact invitation on the Session Board. Show the evidence straight away after an import. */
export function SourceReviewNotice({
  project = '',
  revision = 0,
}: {
  project?: string;
  revision?: number;
}) {
  const { reviews, refresh, pin } = useSourceReviews(project, revision);
  const [open, setOpen] = useState(false);
  const navigate = useNavigate();
  const toast = useToast();
  if (!reviews.length) return null;
  return (
    <section
      data-testid="source-review-notice"
      aria-label="Source reviews"
      className="max-h-[60vh] shrink-0 overflow-auto rounded-lg border bg-card px-5"
    >
      <div className="flex flex-wrap items-center gap-3 py-3">
        <FileDiff aria-hidden className="size-4 text-state-waiting" />
        <p className="mr-auto text-sm font-medium">
          {counted(reviews.length, 'source review')} pending
        </p>
        {!project && (
          <Button size="sm" variant="outline" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? 'Collapse' : 'Review'}
          </Button>
        )}
      </div>
      {(project || open) &&
        reviews.map((review) => {
          const select = (path: string) =>
            navigate?.({ kind: 'vault', project: review.project, path });
          return (
            <SourceReviewPanel
              key={review.id}
              review={review}
              pin={pin}
              onSelect={select}
              done={async (receipt) => {
                toast(
                  'Review recorded.',
                  'confirmation',
                  receipt ? { label: 'View receipt', onFollow: () => select(receipt) } : undefined,
                );
                await refresh();
              }}
            />
          );
        })}
    </section>
  );
}
