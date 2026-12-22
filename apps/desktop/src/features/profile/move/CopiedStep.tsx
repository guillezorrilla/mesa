import type { MoveEnd } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { Muted } from '@/components/Muted';
import { MoveList } from './MoveList';
import { ProfileName } from './ProfileName';

/** A move whose copy is there: what the person can still do with it, or what they did. */
export type Copied = { id: string; from: string; to: string; whole: boolean };
export type Ending = 'finish' | 'undo';

export function CopiedStep(props: {
  copied: Copied;
  /** What the person is asked once more about. */
  asking: Ending | undefined;
  ended: { how: Ending; result: MoveEnd } | undefined;
}) {
  const { copied, asking, ended } = props;
  const from = <ProfileName name={copied.from} />;
  const to = <ProfileName name={copied.to} />;
  if (ended)
    return (
      <>
        <p className="text-sm leading-6">
          {counted(ended.result.removed, 'thing')} removed from {ended.how === 'finish' ? from : to}
          .
        </p>
        <MoveList name="Left as they are" open items={ended.result.stays} />
        {ended.result.stays.length > 0 && (
          <Muted size="xs">You can remove these later: open Move projects again.</Muted>
        )}
      </>
    );
  if (asking === 'finish')
    return (
      <p data-testid="move-ask-finish" className="text-sm leading-6">
        The projects, their sessions, bots and settings are removed from {from}. After that only the
        copy in {to} is left.{' '}
        <span className="font-medium">
          {copied.whole
            ? 'The old vault stays, whole, with every note in it.'
            : 'The old vault stays. Only the notes of these projects leave it.'}
        </span>
      </p>
    );
  if (asking === 'undo')
    return (
      <p data-testid="move-ask-undo" className="text-sm leading-6">
        What was copied is removed from {to}. Nothing changes in {from}. What you changed in the
        copy since is kept and listed.
      </p>
    );
  return (
    <p className="text-sm leading-6">
      Open {to} and look around. The original is still in {from}, and you can remove it later from
      here.
    </p>
  );
}
