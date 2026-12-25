import type { PrDetail } from '@mesa/core';
import { counted, PR_CLIS } from '@mesa/core/browser';
import { Sparkles } from 'lucide-react';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import type { FinishAs } from '@/lib/client/projects/prs';
import type { PrAsks } from '../asking/usePrAsks';
import { myDrafts } from '../drafts';
import { hasMoved } from '../threads/threadPlace';
import { useKeptText } from '../writing/useKeptText';
import { useSave } from '../writing/useSave';
import { FinishWarnings } from './FinishWarnings';

const VERDICTS = [
  ['comment', 'Comment', 'Send your comments, with no verdict.'],
  ['approve', 'Approve', 'It is good to merge.'],
  ['changes', 'Request changes', 'It should not merge until these are fixed.'],
] as const satisfies readonly (readonly [FinishAs, string, string])[];

const SEND: Record<FinishAs, string> = {
  comment: 'Send comments',
  approve: 'Approve',
  changes: 'Request changes',
};

/**
 * Sends the person's review with their verdict and a few words, saying first what goes and what
 * does not. The words are kept until they are sent, and a failure leaves everything as it was.
 */
export function FinishDialog(props: {
  pr: PrDetail;
  asks: Pick<PrAsks, 'who' | 'summary'>;
  /** Sends it for the `head` that was read; resolves to why it did not go, or nothing once it did. */
  onFinish: (as: FinishAs, text: string, head?: string) => Promise<string | undefined>;
  /** Closes it for what is new, when the branch moved while it was open. */
  onNew: () => void;
  /** Closes it for the first finding to decide on. */
  onDecide: () => void;
  onClose: () => void;
}) {
  const { pr, asks, onClose } = props;
  // Never kept: an approval is picked each time.
  const [as, setAs] = useState<FinishAs>('comment');
  const [text, keep] = useKeptText(pr, 'finish');
  const { busy, failed, run, clear } = useSave(pr, 'finish');
  // The one that was read when this opened: a review is of that, not of what was pushed since.
  const [head] = useState(pr.headSha);
  const moved = hasMoved(head, pr.headSha);
  // Written for me into the same words, which I can change; nothing is sent by it.
  const writing = useSave(pr, 'summary');
  const mine = myDrafts(pr).length;
  const empty = as !== 'approve' && !text.trim() && mine === 0;
  const host = PR_CLIS[pr.provider].name;
  const send = () =>
    run(
      () => props.onFinish(as, text, head),
      () => {
        keep(undefined);
        onClose();
      },
    );
  const write = () =>
    writing.run(
      // After what I wrote already.
      (stopped) =>
        asks.summary((words) => keep(text.trim() ? `${text.trim()}\n\n${words}` : words), stopped),
      () => undefined,
    );
  return (
    <ActionDialog
      testId="finish-review-dialog"
      size="wide"
      title={pr.mine ? 'Send your comments' : 'Finish your review'}
      description={
        mine
          ? `Sends ${counted(mine, 'comment')} to ${host} in your name.`
          : `You have no draft comments, so only your ${pr.mine ? '' : 'verdict and '}words go to ${host}.`
      }
      note={empty ? 'Write a few words, or comment on a line first.' : undefined}
      cancel="Not yet"
      submit={{
        label: busy ? 'Sending' : SEND[as],
        testId: 'confirm-finish-review',
        disabled: busy || empty || writing.busy || moved,
      }}
      onSubmit={() => void send()}
      // While it is sent there is an answer to wait for.
      onCancel={() => !busy && onClose()}
    >
      {/* No one approves or refuses their own. */}
      {!pr.mine && (
        <ChoiceCards label="Your verdict" value={as} choices={VERDICTS} onChange={setAs} />
      )}
      <Textarea
        aria-label="Your words"
        placeholder={
          pr.mine ? 'A few words, if you like' : `A few words for ${pr.author}, if you like`
        }
        value={text}
        readOnly={busy || writing.busy}
        className="max-h-60 min-h-24 text-sm"
        onChange={(event) => keep(event.target.value)}
      />
      {asks.who && mine > 0 && (
        <div className="-mt-2 grid justify-items-start gap-1">
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              size="xs"
              variant="ghost"
              disabled={busy || writing.busy}
              onClick={() => void write()}
            >
              <Sparkles aria-hidden />
              {writing.busy ? `${asks.who} is writing it` : 'Write it from my comments'}
            </Button>
            {writing.busy && (
              <Button type="button" size="xs" variant="outline" onClick={writing.stop}>
                Cancel
              </Button>
            )}
          </div>
          <ErrorLine>{writing.failed}</ErrorLine>
        </div>
      )}
      <FinishWarnings pr={pr} approving={as === 'approve'} onDecide={props.onDecide} />
      {moved && !busy ? (
        <ErrorLine className="[overflow-wrap:anywhere]">
          {failed ?? 'The branch has new commits since you opened this, so nothing was sent'}.{' '}
          <Button
            type="button"
            variant="link"
            className="h-auto p-0 align-baseline"
            onClick={() => {
              clear();
              props.onNew();
            }}
          >
            {/* What came since a review shows only after one; before that it is all the changes. */}
            {pr.reviewed ? 'See what is new' : 'Read the changes again'}
          </Button>
        </ErrorLine>
      ) : (
        <ErrorLine className="whitespace-pre-wrap [overflow-wrap:anywhere]">{failed}</ErrorLine>
      )}
    </ActionDialog>
  );
}
