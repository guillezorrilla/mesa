import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';

/** Why the machine could not be read, and the button that tries again; nothing without an error. */
export function LookAgain(props: {
  error: string | undefined;
  looking: boolean;
  onLook: () => void;
}) {
  const { error, looking, onLook } = props;
  if (!error) return null;
  return (
    <div className="space-y-2">
      <ErrorLine>{error}</ErrorLine>
      <Button size="sm" variant="outline" disabled={looking} onClick={onLook}>
        {looking ? 'Checking' : 'Check again'}
      </Button>
    </div>
  );
}
