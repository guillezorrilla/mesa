import { Button } from '@/components/ui/button';

/** Back on the left, and the one thing to do next on the right. */
export function StepFoot(props: {
  onBack?: () => void;
  next: string;
  onNext?: () => void;
  disabled?: boolean;
  busy?: boolean;
  /** The step's real button is above, so this one is quiet. */
  quiet?: boolean;
}) {
  return (
    <div className="flex items-center justify-between gap-2">
      {props.onBack ? (
        <Button type="button" variant="outline" disabled={props.busy} onClick={props.onBack}>
          Back
        </Button>
      ) : (
        <span />
      )}
      <Button
        type={props.onNext ? 'button' : 'submit'}
        variant={props.quiet ? 'outline' : 'default'}
        data-testid="bucket-next"
        disabled={props.disabled || props.busy}
        onClick={props.onNext}
      >
        {props.next}
      </Button>
    </div>
  );
}
