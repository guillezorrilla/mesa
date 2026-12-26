import type { MoveEnd } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { ArrowRightLeft, type LucideIcon, Trash2, Undo2 } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { StepStack } from '@/components/steps/StepStack';
import { Muted } from '@/components/text/Muted';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { type Copied, CopiedStep, type Ending } from './CopiedStep';
import { MOVE_PARTS } from './moveWords';

const ASK: Record<
  Ending,
  {
    icon: LucideIcon;
    open: string;
    line: string;
    title: string;
    after: string;
    submit: string;
    acting: string;
    command: 'moves.finish' | 'moves.undo';
  }
> = {
  finish: {
    icon: Trash2,
    open: 'Remove the originals...',
    line: 'They go from this profile. This cannot be undone.',
    title: 'Remove the originals?',
    after: 'Only what was copied and checked is removed. This cannot be undone.',
    submit: 'Remove originals',
    acting: 'Removing...',
    command: 'moves.finish',
  },
  undo: {
    icon: Undo2,
    open: 'Undo the copy...',
    line: 'The copy goes. Everything stays in this profile.',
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
    : 'There is nothing left to do.';

/** One thing to do with the copy, besides keeping both. */
function Way(props: {
  testId: string;
  icon: LucideIcon;
  title: string;
  line: string;
  danger?: boolean;
  disabled: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      data-testid={props.testId}
      disabled={props.disabled}
      onClick={props.onClick}
      className="flex w-full items-start gap-3 px-3 py-2.5 text-left text-sm outline-none enabled:hover:bg-accent focus-visible:bg-accent disabled:opacity-50"
    >
      <props.icon
        aria-hidden
        className={cn(
          'mt-0.5 size-4 shrink-0 text-muted-foreground',
          props.danger && 'text-destructive',
        )}
      />
      <span className="min-w-0">
        <span className={cn('block truncate font-medium', props.danger && 'text-destructive')}>
          {props.title}
        </span>
        <Muted size="xs">{props.line}</Muted>
      </span>
    </button>
  );
}

/** The last step: both are kept, unless the person says otherwise and says it once more. */
export function CopiedDialog(props: {
  copied: Copied;
  onClose: (removed: boolean) => Promise<void> | void;
  /** Opens Mesa on the profile the copy is in. */
  onOpen: () => Promise<void>;
}) {
  const { copied } = props;
  const [asking, setAsking] = useState(copied.left);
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
    if (copied.left) return close();
    setFailed(undefined);
    setAsking(undefined);
  };
  if (asking)
    return (
      <ActionDialog
        testId="move-projects"
        size="medium"
        // Opened on its own it is the move itself; over the copy it is a question, and Escape goes back.
        setup={!!copied.left}
        error={failed}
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
      </ActionDialog>
    );
  return (
    <ActionDialog
      testId="move-projects"
      size="medium"
      setup
      error={failed}
      title={ended ? endedTitle(ended.how, ended.result) : 'Your copy is ready'}
      description={
        ended
          ? outcome(ended.result)
          : 'Everything was copied and checked. Nothing is removed here.'
      }
      finished
      submit={{ label: ended ? 'Done' : 'Keep both', testId: 'move-keep', disabled: acting }}
      onSubmit={close}
      onCancel={close}
    >
      {ended ? (
        <CopiedStep copied={copied} asking={undefined} ended={ended} />
      ) : (
        <StepStack
          className="min-h-[27rem]"
          at={2}
          onOpen={() => {}}
          parts={MOVE_PARTS.map((part, index) => ({
            ...part,
            done: index < 2,
            opens: false,
            body: index === 2 && (
              <>
                {/* Not a way out of it: a second Enter would take it. */}
                <div data-first-focus tabIndex={-1} className="outline-none">
                  <CopiedStep copied={copied} asking={undefined} ended={undefined} />
                </div>
                <div className="divide-y overflow-hidden rounded-lg border bg-card/60">
                  <Way
                    testId="move-open-profile"
                    icon={ArrowRightLeft}
                    title={`Open ${copied.to} profile`}
                    line="Mesa switches to the copy."
                    disabled={acting}
                    onClick={() => run(props.onOpen)}
                  />
                  {(['undo', 'finish'] as const).map((how) => (
                    <Way
                      key={how}
                      testId={`move-${how}`}
                      icon={ASK[how].icon}
                      title={ASK[how].open}
                      line={ASK[how].line}
                      danger={how === 'finish'}
                      disabled={acting}
                      onClick={() => setAsking(how)}
                    />
                  ))}
                </div>
              </>
            ),
          }))}
        />
      )}
    </ActionDialog>
  );
}
