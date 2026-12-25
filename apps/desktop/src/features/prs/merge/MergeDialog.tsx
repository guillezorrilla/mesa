import type { PrMergeMethod } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { TriangleAlert } from 'lucide-react';
import { useState, useTransition } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { MergeElsewhere } from './MergeElsewhere';
import { heldBy, type Mergeable, mergeSays } from './mergeWords';

export const WHEN_READY = 'Merge when checks pass';

/** What the person confirmed: `yes` to what core refuses without one, and the `head` they were shown. */
export type Confirmed = { yes: boolean; head?: string };

/**
 * Asks before the pull request is merged with `method`, or with `auto` once GitHub finds it ready,
 * naming its checks, its open comments and what its rules still wait for. A default Mesa cannot do
 * leads to the provider's own page. It closes once `onMerge` is through.
 */
export function MergeDialog(props: {
  pr: Mergeable;
  /** The way to merge it; none when the provider did not say or Mesa cannot do its default. */
  method?: PrMergeMethod;
  auto?: boolean;
  /** The head the person was shown, when that is not the one `pr` has. */
  head?: string;
  onMerge: (confirmed: Confirmed) => Promise<void>;
  onClose: () => void;
}) {
  const { pr, method, auto = false } = props;
  // As it was when this opened: a push while it is open is not what the person says yes to.
  const [head] = useState(props.head ?? pr.headSha);
  const [merging, startMerge] = useTransition();
  const elsewhere = !method && pr.merge?.elsewhere;
  if (elsewhere) return <MergeElsewhere pr={pr} way={elsewhere} onClose={props.onClose} />;
  const held = heldBy(pr, auto);
  const yes = held.length > 0 || pr.checks === 'failing';
  const merge = () =>
    startMerge(async () => {
      await props.onMerge({ yes, head });
      props.onClose();
    });
  const label = auto ? WHEN_READY : 'Merge';
  return (
    <ActionDialog
      testId="merge-pr-dialog"
      size="wide"
      title={
        auto
          ? `Merge #${pr.number} into ${pr.base} when checks pass?`
          : `Merge #${pr.number} into ${pr.base}?`
      }
      description={
        <>
          <span className="mb-2 block [overflow-wrap:anywhere]">{pr.title}</span>
          {mergeSays(pr, method, auto)}
        </>
      }
      cancel="Not yet"
      submit={{
        label: held.length ? 'Try anyway' : yes ? 'Merge anyway' : label,
        testId: 'confirm-merge-pr',
        disabled: merging,
        ...(yes ? { variant: 'destructive' as const } : {}),
      }}
      onSubmit={merge}
      onCancel={props.onClose}
    >
      {held.length > 0 && (
        <div data-testid="merge-held" className="flex items-start gap-2.5 text-sm">
          <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
          <div className="min-w-0 [overflow-wrap:anywhere]">
            <p className="font-medium">{PR_CLIS[pr.provider].name} does not let it merge yet</p>
            <ul className="mt-1 grid gap-1 text-muted-foreground">
              {held.map((why) => (
                <li key={why}>{why}</li>
              ))}
            </ul>
          </div>
        </div>
      )}
    </ActionDialog>
  );
}
