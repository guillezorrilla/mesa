import type { MoveEnd } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { NamedSteps } from '@/components/NamedSteps';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/useAct';
import { useCall } from '@/lib/useCommand';
import { type Copied, CopiedStep, type Ending } from './CopiedStep';
import { MOVE_STEPS } from './moveWords';
import { ProfileName } from './ProfileName';

const ASK: Record<
  Ending,
  { title: string; submit: string; command: 'moves.finish' | 'moves.undo' }
> = {
  finish: {
    title: 'Remove the original?',
    submit: 'Remove the original',
    command: 'moves.finish',
  },
  undo: { title: 'Take the copy back?', submit: 'Take the copy back', command: 'moves.undo' },
};

function endedTitle(how: Ending, { stays }: MoveEnd) {
  if (stays.length > 0) return how === 'finish' ? 'Partly removed' : 'Partly taken back';
  return how === 'finish' ? 'Original removed' : 'Copy taken back';
}

/** The last step: both are kept, unless the person says otherwise and says it once more. */
export function CopiedDialog(props: {
  copied: Copied;
  onClose: (removed: boolean) => Promise<void> | void;
}) {
  const { copied } = props;
  const [asking, setAsking] = useState<Ending>();
  const [ended, setEnded] = useState<{ how: Ending; result: MoveEnd }>();
  const [failed, setFailed] = useState<string>();
  const { acting, act } = useAct();
  const call = useCall();
  const close = () =>
    act(async () => {
      await props.onClose(ended?.how === 'finish');
      return undefined;
    });
  const end = (how: Ending) =>
    act(async () => {
      setFailed(undefined);
      const result = await call(ASK[how].command, { id: copied.id });
      if (result.ok) setEnded({ how, result: result.data });
      else setFailed(result.error.message);
      return undefined;
    });
  const asks = ended ? undefined : asking;
  const choices = (
    <span className="-ml-3 flex">
      {(['finish', 'undo'] as const).map((how) => (
        <Button
          key={how}
          type="button"
          variant="ghost"
          data-testid={`move-${how}`}
          onClick={() => setAsking(how)}
        >
          {ASK[how].submit}...
        </Button>
      ))}
    </span>
  );
  const back = (
    <Button
      type="button"
      variant="ghost"
      className="-ml-3"
      disabled={acting}
      onClick={() => {
        setFailed(undefined);
        setAsking(undefined);
      }}
    >
      Back
    </Button>
  );
  return (
    <ActionDialog
      testId="move-projects"
      size="wide"
      title={
        ended ? endedTitle(ended.how, ended.result) : asks ? ASK[asks].title : 'Copied and checked'
      }
      description={
        ended?.how === 'undo' ? (
          'Nothing changed in this profile.'
        ) : (
          <>
            The projects are in <ProfileName name={copied.to} /> now.
          </>
        )
      }
      finished={!asks}
      submit={
        asks
          ? {
              label: acting ? 'Removing...' : ASK[asks].submit,
              testId: 'move-end',
              disabled: acting,
              variant: 'destructive',
            }
          : { label: ended ? 'Close' : 'Keep both', testId: 'move-keep', disabled: acting }
      }
      note={ended ? undefined : asks ? back : choices}
      onSubmit={() => void (asks ? end(asks) : close())}
      onCancel={() => void close()}
    >
      <NamedSteps steps={MOVE_STEPS} current={2} />
      <CopiedStep copied={copied} asking={asks} ended={ended} />
      {failed && (
        <p role="alert" className="break-words text-sm text-destructive">
          {failed}
        </p>
      )}
    </ActionDialog>
  );
}
