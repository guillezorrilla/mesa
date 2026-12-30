import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import type { ImportReport } from './review';

export function ImportReceipt({ report, undo }: { report: ImportReport; undo: () => void }) {
  return (
    <div className="shrink-0 border-b bg-panel px-4 py-2">
      <FoldGroup
        name="Import details"
        folded
        action={
          <Button size="sm" variant="outline" onClick={undo}>
            Undo import
          </Button>
        }
      >
        <ul className="max-h-32 overflow-auto text-xs [overflow-wrap:anywhere]">
          {report.details.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      </FoldGroup>
      <p role="status" className="text-muted-foreground text-xs tabular-nums">
        {report.counts}
      </p>
    </div>
  );
}
