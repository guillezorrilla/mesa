import type { PrDetail } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { TriangleAlert } from 'lucide-react';
import { undecided } from '../drafts';

/** What to know before a review is sent: a check that fails under an approval, and what stays behind. */
export function FinishWarnings(props: { pr: PrDetail; approving: boolean }) {
  const { pr } = props;
  const failing = pr.checkList.filter(({ state }) => state === 'failing').length;
  const findings = undecided(pr);
  const warnings = [
    ...(props.approving && pr.checks === 'failing'
      ? [
          failing
            ? `${counted(failing, 'check')} ${failing === 1 ? 'fails' : 'fail'} on what you approve.`
            : 'Its checks fail on what you approve.',
        ]
      : []),
    ...(findings
      ? [
          `${counted(findings, 'finding')} from the agent ${findings === 1 ? 'is' : 'are'} not decided yet and will not be sent.`,
        ]
      : []),
  ];
  if (!warnings.length) return null;
  return (
    <ul className="grid gap-2 text-sm">
      {warnings.map((text) => (
        <li key={text} className="flex items-start gap-2.5">
          <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
          {text}
        </li>
      ))}
    </ul>
  );
}
