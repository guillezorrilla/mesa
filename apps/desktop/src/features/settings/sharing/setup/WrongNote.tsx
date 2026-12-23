import { CircleAlert } from 'lucide-react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Button, buttonVariants } from '@/components/ui/button';
import type { Wrong } from './useBucketSetup';

/** What is wrong with the bucket or the paste, and the way to mend it. */
export function WrongNote({ wrong }: { wrong: Wrong }) {
  return (
    <div
      role="alert"
      data-testid="bucket-wrong"
      className="flex items-start gap-3 rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-3 text-sm"
    >
      <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-destructive" />
      <div className="min-w-0 flex-1 break-words">
        {wrong.title}
        {wrong.fix && <p className="text-muted-foreground">{wrong.fix}</p>}
      </div>
      {wrong.reason === 'public' && wrong.page ? (
        <ExternalLink
          href={wrong.page}
          className={buttonVariants({ size: 'sm', variant: 'outline' })}
        >
          Open the bucket
        </ExternalLink>
      ) : (
        wrong.back && (
          <Button size="sm" type="button" variant="outline" onClick={wrong.back}>
            Go to that step
          </Button>
        )
      )}
    </div>
  );
}
