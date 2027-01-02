import type { ReactNode } from 'react';
import { SplitButton } from '@/components/controls/SplitButton';
import { Button } from '@/components/ui/button';

/** Opens the review session the pull request has, in place of starting one. */
export function OpenReviewButton(props: {
  variant?: 'default' | 'outline';
  onOpen: () => void;
  /** What else can be done with it, in a menu beside it. */
  more?: ReactNode;
}) {
  if (props.more)
    return (
      <SplitButton
        variant={props.variant}
        testId="open-review"
        menuLabel="More for this pull request"
        menu={props.more}
        onClick={props.onOpen}
      >
        Open review
      </SplitButton>
    );
  return (
    <Button size="sm" variant={props.variant} data-testid="open-review" onClick={props.onOpen}>
      Open review
    </Button>
  );
}
