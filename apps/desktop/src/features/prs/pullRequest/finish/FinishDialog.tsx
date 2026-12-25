import type { PrDetail } from '@mesa/core';
import { counted, PR_CLIS } from '@mesa/core/browser';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import type { FinishAs } from '@/lib/client/projects/prs';
import { useKeptText } from '../writing/useKeptText';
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
  /** Resolves to why it did not go, or nothing once it did. */
  onFinish: (as: FinishAs, text: string) => Promise<string | undefined>;
  onClose: () => void;
}) {
  const { pr, onClose } = props;
  // Never kept: an approval is picked each time.
  const [as, setAs] = useState<FinishAs>('comment');
  const [text, keep] = useKeptText(pr, 'finish');
  const [failed, setFailed] = useState<string>();
  const { act, acting } = useAct();
  const mine = pr.drafts.filter((draft) => !draft.finding).length;
  const empty = as !== 'approve' && !text.trim() && mine === 0;
  const host = PR_CLIS[pr.provider].name;
  const send = () =>
    act(async () => {
      setFailed(undefined);
      const why = await props.onFinish(as, text);
      if (why !== undefined) {
        setFailed(why);
        return undefined;
      }
      keep(undefined);
      onClose();
      return undefined;
    });
  return (
    <ActionDialog
      testId="finish-review-dialog"
      size="wide"
      title="Finish your review"
      description={
        mine
          ? `Sends ${counted(mine, 'comment')} to ${host} in your name.`
          : `You have no draft comments, so only your verdict and words go to ${host}.`
      }
      note={empty ? 'Write a few words, or comment on a line first.' : undefined}
      cancel="Not yet"
      submit={{
        label: acting ? 'Sending' : SEND[as],
        testId: 'confirm-finish-review',
        disabled: acting || empty,
      }}
      onSubmit={() => void send()}
      // While it is sent there is an answer to wait for.
      onCancel={() => !acting && onClose()}
    >
      <ChoiceCards label="Your verdict" value={as} choices={VERDICTS} onChange={setAs} />
      <Textarea
        aria-label="Your words"
        placeholder={`A few words for ${pr.author}, if you like`}
        value={text}
        readOnly={acting}
        className="max-h-60 min-h-24 text-sm"
        onChange={(event) => keep(event.target.value)}
      />
      <FinishWarnings pr={pr} approving={as === 'approve'} />
      <ErrorLine className="whitespace-pre-wrap [overflow-wrap:anywhere]">{failed}</ErrorLine>
    </ActionDialog>
  );
}
