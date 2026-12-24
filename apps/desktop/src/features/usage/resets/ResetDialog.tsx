import type { PlanLimitWindow } from '@mesa/core';
import { RotateCcw } from 'lucide-react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { useNow } from '@/lib/time/useNow';
import { resetsIn } from '../limits/limitText';
import { percentText } from '../limits/percentShown';
import { resetsText } from './resetCredits';

/**
 * The confirm before a Codex reset credit is spent (#1355, B): what it refills and what is left
 * after, Cancel first, and no "Don't ask again", since a credit cannot be given back.
 */
export function ResetDialog(props: {
  limit: PlanLimitWindow;
  available: number;
  busy: boolean;
  onUse: () => void;
  onCancel: () => void;
}) {
  const now = useNow();
  const { limit } = props;
  const left = props.available - 1;
  const resets = limit.resets ? `, resets ${resetsIn(limit.resets, now)}` : '';
  const rows = [
    ['Refills', `${limit.window} limit, ${percentText(limit.percent, 'used')}${resets}`],
    ['Left after', left > 0 ? resetsText(left) : 'none'],
    ['Account', 'the one Codex is signed in to'],
  ];
  return (
    <ActionDialog
      testId="reset-dialog"
      title={
        <span className="flex items-center gap-2">
          <RotateCcw aria-hidden className="size-4 text-state-waiting" />
          Use a Codex reset?
        </span>
      }
      description={`Spends 1 of your ${props.available} reset credit${props.available === 1 ? '' : 's'} and refills the Codex ${limit.window} limit now. This cannot be undone.`}
      submit={{ label: 'Use 1 reset', testId: 'reset-use', disabled: props.busy }}
      onSubmit={props.onUse}
      onCancel={props.onCancel}
    >
      <dl className="grid grid-cols-[6rem_1fr] gap-x-4 gap-y-1.5 rounded-md border bg-muted/40 px-3 py-2 text-xs">
        {rows.map(([term, detail]) => (
          <div key={term} className="contents">
            <dt className="text-muted-foreground">{term}</dt>
            <dd>{detail}</dd>
          </div>
        ))}
      </dl>
    </ActionDialog>
  );
}
