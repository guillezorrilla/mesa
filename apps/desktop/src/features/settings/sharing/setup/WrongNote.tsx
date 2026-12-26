import { ExternalLink } from '@/components/controls/ExternalLink';
import { Notice } from '@/components/status/Notice';
import { Button, buttonVariants } from '@/components/ui/button';
import type { Wrong } from './useBucketSetup';

/** What is wrong with the bucket or the paste, and the way to mend it. */
export function WrongNote({ wrong }: { wrong: Wrong }) {
  return (
    <div data-testid="bucket-wrong">
      <Notice
        title={wrong.title}
        action={
          wrong.reason === 'public' && wrong.page ? (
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
          )
        }
      >
        {wrong.fix}
      </Notice>
    </div>
  );
}
