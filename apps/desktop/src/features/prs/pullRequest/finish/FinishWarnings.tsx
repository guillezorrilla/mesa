import type { PrDetail } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { undecided } from '../drafts';

/** What to know before a review is sent: a check that fails under an approval, and what stays behind. */
export function FinishWarnings(props: {
  pr: PrDetail;
  approving: boolean;
  /** Goes to the first finding to decide on. */
  onDecide: () => void;
}) {
  const { pr } = props;
  const failing = pr.checkList.filter(({ state }) => state === 'failing').length;
  const findings = undecided(pr).length;
  const fails = props.approving && pr.checks === 'failing';
  if (!fails && !findings) return null;
  return (
    <ul className="grid gap-2 text-sm">
      {fails && (
        <Warning>
          {failing
            ? `${counted(failing, 'check')} ${failing === 1 ? 'fails' : 'fail'} on what you approve.`
            : 'Its checks fail on what you approve.'}
        </Warning>
      )}
      {findings > 0 && (
        <Warning>
          {counted(findings, 'finding')} from the agent {findings === 1 ? 'is' : 'are'} not decided
          yet and will not be sent.{' '}
          <Button
            type="button"
            variant="link"
            className="h-auto p-0 align-baseline"
            onClick={props.onDecide}
          >
            Look at {findings === 1 ? 'it' : 'them'}
          </Button>
        </Warning>
      )}
    </ul>
  );
}

function Warning(props: { children: ReactNode }) {
  return (
    <li className="flex items-start gap-2.5">
      <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
      <span>{props.children}</span>
    </li>
  );
}
