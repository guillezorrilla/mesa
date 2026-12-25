import type { PrRow } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useRun } from '@/lib/calls/useCommand';
import { MergeDialog } from '../../pullRequest/MergeDialog';

/** Merges a pull request that is ready, squashed as Mesa does unless told otherwise, once confirmed. */
export function MergeStep(props: {
  pr: PrRow;
  variant: 'default' | 'outline';
  onMerged: () => Promise<void>;
}) {
  const { project, number, checks } = props.pr;
  const run = useRun();
  const [asking, setAsking] = useState(false);
  return (
    <>
      <Button
        size="sm"
        variant={props.variant}
        className="min-w-28"
        data-testid="step-merge"
        onClick={() => setAsking(true)}
      >
        Merge
      </Button>
      {asking && (
        <MergeDialog
          pr={{ number, checks: !checks || checks.state === 'none' ? null : checks.state }}
          method="squash"
          onMerge={async (yes) => {
            const ref = { project, number, method: 'squash' as const };
            if (await run('prs.merge', yes ? { ...ref, yes } : ref)) await props.onMerged();
          }}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  );
}
