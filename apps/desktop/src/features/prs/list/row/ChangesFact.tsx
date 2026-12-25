import type { PrRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { Stat } from '@/components/figures/Stat';
import { UnknownFact } from '../../UnknownFact';

/** How much a pull request changes: its lines, over its files. */
export function ChangesFact({ pr }: { pr: Pick<PrRow, 'additions' | 'deletions' | 'files'> }) {
  if (pr.files === null) return <UnknownFact />;
  return (
    <span className="grid">
      <Stat added={pr.additions} removed={pr.deletions} />
      <span className="text-muted-foreground text-xs">{counted(pr.files, 'file')}</span>
    </span>
  );
}
