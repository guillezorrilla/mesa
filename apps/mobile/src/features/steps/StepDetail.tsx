import type { PhoneStep } from '@mesa/core/phone';
import { Suspense } from 'react';
import { BusyLine } from '@/components/BusyLine';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { StepText } from './StepText';
import { useOpenEdit } from './useOpenEdit';
import { useStepRead } from './useStepRead';

/** Reading the current diff remains available even if this Mac has no recorded patch. */
export function StepDetail({ id, step }: { id: string; step: PhoneStep }) {
  const read = useStepRead(id, step.id);
  const edit = step.type === 'edit';
  return (
    <>
      {edit ? (
        <Text variant="muted" className="text-xs">
          Recorded edit
        </Text>
      ) : null}
      <Suspense fallback={<BusyLine label="Reading..." />}>
        <StepText read={read} edit={edit} />
      </Suspense>
      {edit ? <CurrentDiffButton id={id} path={step.path} /> : null}
    </>
  );
}

function CurrentDiffButton({ id, path }: { id: string; path: string }) {
  const { open, pending } = useOpenEdit(id, path);
  return (
    <Button variant="ghost" disabled={pending} onPress={open} className="min-h-11 self-start px-1">
      <Text className="text-sm font-medium text-state-working">
        {pending ? 'Checking changes...' : 'Open current diff'}
      </Text>
    </Button>
  );
}
