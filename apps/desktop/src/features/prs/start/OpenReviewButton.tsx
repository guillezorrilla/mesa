import { Button } from '@/components/ui/button';

/** Opens the review session the pull request has, in place of starting one. */
export function OpenReviewButton(props: { variant?: 'default' | 'outline'; onOpen: () => void }) {
  return (
    <Button size="sm" variant={props.variant} data-testid="open-review" onClick={props.onOpen}>
      Open review
    </Button>
  );
}
