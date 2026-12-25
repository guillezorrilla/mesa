import type { MergeMethod, PrDetail } from '@mesa/core';
import { MERGE_LABELS, MERGE_METHODS } from '@mesa/core/browser';
import { Clock, GitMerge } from 'lucide-react';
import { useState } from 'react';
import { SplitButton } from '@/components/controls/SplitButton';
import {
  DropdownMenuCheckboxItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu';
import { MergeDialog, WHEN_READY } from './MergeDialog';

/**
 * Merges the PR through gh with the method picked in its menu, squash by default, once MergeDialog
 * is confirmed. Its menu's Merge when checks pass turns on GitHub auto-merge with that method
 * instead of merging now.
 */
export function MergeButton(props: {
  pr: Pick<PrDetail, 'number' | 'checks'>;
  onMerge: (method: MergeMethod, yes: boolean, auto: boolean) => Promise<void>;
}) {
  const [method, setMethod] = useState<MergeMethod>('squash');
  const [auto, setAuto] = useState(false);
  const [confirming, setConfirming] = useState(false);
  return (
    <>
      <SplitButton
        testId="merge-pr"
        menuTestId="merge-method"
        menuLabel="How to merge"
        variant="outline"
        onClick={() => setConfirming(true)}
        menu={
          <>
            <DropdownMenuLabel>Merge method</DropdownMenuLabel>
            {MERGE_METHODS.map((m) => (
              <DropdownMenuCheckboxItem
                key={m}
                data-testid={`merge-method-${m}`}
                checked={method === m}
                onCheckedChange={() => setMethod(m)}
              >
                {MERGE_LABELS[m]}
              </DropdownMenuCheckboxItem>
            ))}
            <DropdownMenuSeparator />
            <DropdownMenuCheckboxItem
              data-testid="merge-when-ready"
              checked={auto}
              onCheckedChange={(on) => setAuto(on === true)}
            >
              {WHEN_READY}
            </DropdownMenuCheckboxItem>
          </>
        }
      >
        {auto ? <Clock aria-hidden /> : <GitMerge aria-hidden />}
        {auto ? WHEN_READY : MERGE_LABELS[method]}
      </SplitButton>
      {confirming && (
        <MergeDialog
          pr={props.pr}
          method={method}
          auto={auto}
          onMerge={(yes) => props.onMerge(method, yes, auto)}
          onClose={() => setConfirming(false)}
        />
      )}
    </>
  );
}
