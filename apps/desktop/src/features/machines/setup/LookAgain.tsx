import { RotateCw } from 'lucide-react';
import { Notice } from '@/components/status/Notice';
import { Spinner } from '@/components/status/Spinner';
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
    <Notice
      title="The machine could not be read"
      action={
        <Button size="sm" variant="outline" disabled={looking} onClick={onLook}>
          {looking ? <Spinner /> : <RotateCw aria-hidden />}
          {looking ? 'Trying...' : 'Try again'}
        </Button>
      }
    >
      {error}
    </Notice>
  );
}
