import type { PrMergeMethod } from '@mesa/core';
import { MERGE_LABELS } from '@mesa/core/browser';
import { Clock, GitMerge } from 'lucide-react';
import { useState } from 'react';
import { SplitButton } from '@/components/controls/SplitButton';
import { Button } from '@/components/ui/button';
import {
  DropdownMenuCheckboxItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu';
import { type Confirmed, MergeDialog, WHEN_READY } from './MergeDialog';
import type { Mergeable } from './mergeWords';

/** How the person merges it: the way, unless the default is left to core, and now or once it is ready. */
export type Merging = Confirmed & { method?: PrMergeMethod; auto: boolean };

/**
 * Merges the pull request, once MergeDialog is confirmed, the way its repository does by default or one
 * its menu offers of those that are allowed. Where the repository allows it, the menu's Merge when
 * checks pass turns on GitHub auto-merge instead of merging now.
 */
export function MergeButton(props: { pr: Mergeable; onMerge: (how: Merging) => Promise<void> }) {
  const { pr } = props;
  const [picked, pick] = useState<PrMergeMethod>();
  const [wantsAuto, setAuto] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const methods = pr.merge?.methods ?? [];
  const method = picked ?? pr.merge?.method ?? undefined;
  const auto = wantsAuto && pr.merge?.auto === true;
  const label = (
    <>
      {auto ? <Clock aria-hidden /> : <GitMerge aria-hidden />}
      {auto ? WHEN_READY : 'Merge'}
    </>
  );
  const look = { variant: 'outline', onClick: () => setConfirming(true) } as const;
  const hasChoice = pr.merge?.auto || methods.some((each) => each !== method);
  return (
    <>
      {hasChoice ? (
        <SplitButton
          {...look}
          testId="merge-pr"
          menuTestId="merge-method"
          menuLabel="How to merge"
          menu={
            <>
              <DropdownMenuLabel>Merge method</DropdownMenuLabel>
              {methods.map((m) => (
                <DropdownMenuCheckboxItem
                  key={m}
                  data-testid={`merge-method-${m}`}
                  checked={method === m}
                  onCheckedChange={() => pick(m)}
                >
                  {MERGE_LABELS[m]}
                </DropdownMenuCheckboxItem>
              ))}
              {pr.merge?.auto && (
                <>
                  <DropdownMenuSeparator />
                  <DropdownMenuCheckboxItem
                    data-testid="merge-when-ready"
                    checked={auto}
                    onCheckedChange={(on) => setAuto(on === true)}
                  >
                    {WHEN_READY}
                  </DropdownMenuCheckboxItem>
                </>
              )}
            </>
          }
        >
          {label}
        </SplitButton>
      ) : (
        <Button {...look} size="sm" data-testid="merge-pr">
          {label}
        </Button>
      )}
      {confirming && (
        <MergeDialog
          pr={pr}
          method={method}
          auto={auto}
          onMerge={(confirmed) => props.onMerge({ ...confirmed, method, auto })}
          onClose={() => setConfirming(false)}
        />
      )}
    </>
  );
}
