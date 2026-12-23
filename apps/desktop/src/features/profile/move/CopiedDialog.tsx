import type { MoveEnd } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { type Copied, CopiedStep, type Ending } from './CopiedStep';
import { MoveStep } from './MoveStep';

const ASK: Record<
  Ending,
  {
    open: string;
    title: string;
    after: string;
    submit: string;
    acting: string;
    command: 'moves.finish' | 'moves.undo';
  }
> = {
  finish: {
    open: 'Remove the originals...',
    title: 'Remove the originals?',
    after: 'Only what was copied and checked is removed. This cannot be undone.',
    submit: 'Remove originals',
    acting: 'Removing...',
    command: 'moves.finish',
  },
  undo: {
    open: 'Undo the copy...',
    title: 'Undo the copy?',
    after: 'You can copy these projects again later.',
    submit: 'Undo the copy',
    acting: 'Undoing...',
    command: 'moves.undo',
  },
};

function endedTitle(how: Ending, { stays }: MoveEnd) {
  if (stays.length > 0) return 'Not everything was removed';
  return how === 'finish' ? 'Originals removed' : 'Copy undone';
}

const outcome = ({ removed, stays }: MoveEnd) =>
  stays.length > 0
    ? `${counted(removed, 'thing')} removed, ${stays.length} left where ${stays.length === 1 ? 'it was' : 'they were'}.`
    : 'You can close this.';

/** The last step: both are kept, unless the person says otherwise and says it once more. */
export function CopiedDialog(props: {
  copied: Copied;
  onClose: (removed: boolean) => Promise<void> | void;
  /** Opens Mesa on the profile the copy is in. */
  onOpen: () => Promise<void>;
}) {
  const { copied } = props;
  const [asking, setAsking] = useState<Ending>();
  const [ended, setEnded] = useState<{ how: Ending; result: MoveEnd }>();
  const [failed, setFailed] = useState<string>();
  const { acting, act } = useAct();
  const call = useCall();
  const run = (does: () => Promise<void> | void) =>
    void act(async () => {
      await does();
      return undefined;
    });
  const close = () => run(() => props.onClose(ended?.how === 'finish'));
  const end = (how: Ending) =>
    run(async () => {
      setFailed(undefined);
      const result = await call(ASK[how].command, { id: copied.id });
      if (!result.ok) return setFailed(result.error.message);
      setEnded({ how, result: result.data });
      setAsking(undefined);
    });
  const back = () => {
    if (acting) return;
    setFailed(undefined);
    setAsking(undefined);
  };
  const alert = <ErrorLine className="break-words">{failed}</ErrorLine>;
  if (asking)
    return (
      <ActionDialog
        testId="move-projects"
        size="wide"
        title={ASK[asking].title}
        description={ASK[asking].after}
        submit={{
          label: acting ? ASK[asking].acting : ASK[asking].submit,
          testId: 'move-end',
          disabled: acting,
          variant: 'destructive',
        }}
        onSubmit={() => end(asking)}
        onCancel={back}
      >
        <CopiedStep copied={copied} asking={asking} ended={undefined} />
        {alert}
      </ActionDialog>
    );
  return (
    <ActionDialog
      testId="move-projects"
      size="wide"
      title={ended ? endedTitle(ended.how, ended.result) : 'Your copy is ready'}
      description={
        ended
          ? outcome(ended.result)
          : 'Everything was copied and checked. Nothing is removed here.'
      }
      finished
      submit={{ label: ended ? 'Close' : 'Keep both', testId: 'move-keep', disabled: acting }}
      note={
        !ended && (
          <Button
            type="button"
            variant="outline"
            className="text-foreground"
            data-testid="move-open-profile"
            disabled={acting}
            onClick={() => run(props.onOpen)}
          >
            <span className="max-w-56 truncate">Open {copied.to} profile</span>
          </Button>
        )
      }
      onSubmit={close}
      onCancel={close}
    >
      {ended ? (
        <CopiedStep copied={copied} asking={undefined} ended={ended} />
      ) : (
        <MoveStep at={3}>
          <CopiedStep copied={copied} asking={undefined} ended={undefined} />
          <div className="flex flex-wrap justify-between border-t pt-3">
            {(['finish', 'undo'] as const).map((how) => (
              <Button
                key={how}
                type="button"
                size="sm"
                variant="link"
                className="px-0 font-normal text-muted-foreground underline hover:text-foreground"
                data-testid={`move-${how}`}
                disabled={acting}
                onClick={() => setAsking(how)}
              >
                {ASK[how].open}
              </Button>
            ))}
          </div>
        </MoveStep>
      )}
      {alert}
    </ActionDialog>
  );
}
