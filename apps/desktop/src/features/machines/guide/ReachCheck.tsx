import { Check } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** Tries the machine by its name in the SSH config, before it is added. */
export function ReachCheck(props: { name: string; reached: boolean; onReached: () => void }) {
  const { mac } = usePlace();
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  const check = () =>
    act(async () => {
      setError(undefined);
      const tried = await askMac(mac, 'machines.try', { name: props.name });
      if (!tried.ok) setError(tried.error.message);
      // It answers: that Mesa is not on it yet is what the setup is for.
      else if (tried.data.step === 'ssh' || tried.data.step === 'host')
        setError(tried.data.message);
      else props.onReached();
      return undefined;
    });
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-3">
        <Button size="sm" variant="outline" disabled={acting} onClick={() => void check()}>
          {acting ? 'Checking' : 'Check the connection'}
        </Button>
        {props.reached && (
          <p role="status" className="flex items-center gap-1.5 text-sm text-state-idle">
            <Check aria-hidden className="size-4" /> {props.name} answered.
          </p>
        )}
      </div>
      <ErrorLine>{error}</ErrorLine>
    </div>
  );
}
