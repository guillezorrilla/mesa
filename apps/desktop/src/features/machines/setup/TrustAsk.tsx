import type { SetupStep } from '@mesa/core';
import { startTransition, useActionState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** Whether agents on a machine may run in the projects' folders there: asked once, for all of them. */
export function TrustAsk(props: {
  machine: string;
  step: SetupStep;
  /** Reads the machine again, and ends once it did. */
  onDone: () => Promise<unknown>;
}) {
  const { machine, step } = props;
  const { mac } = usePlace();
  const [error, answer, answering] = useActionState(
    async (_: string | undefined, given: 'projects' | 'ask') => {
      const said = await askMac(mac, 'machines.trust', { name: machine, answer: given });
      if (!said.ok) return said.error.message;
      await props.onDone();
      return undefined;
    },
    undefined,
  );
  const give = (given: 'projects' | 'ask') => () => startTransition(() => answer(given));
  return (
    <section aria-label={step.title} className="space-y-2">
      <h3 className="font-medium text-sm">{step.title}</h3>
      <div className="space-y-3 rounded-lg border px-4 py-3">
        <Muted>{step.line}</Muted>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" disabled={answering} onClick={give('projects')}>
            Trust my projects
          </Button>
          <Button size="sm" variant="outline" disabled={answering} onClick={give('ask')}>
            Ask me each time
          </Button>
        </div>
        <ErrorLine>{error}</ErrorLine>
      </div>
    </section>
  );
}
