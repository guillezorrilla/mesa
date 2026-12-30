import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { useCopyText } from '@/lib/calls/useCopyText';
import type { ImportReport } from './review';

export function ImportReceipt({
  report,
  undo,
  workspaceCount,
}: {
  report: ImportReport;
  undo: () => void;
  workspaceCount: number;
}) {
  const copy = useCopyText();
  const relink = 'Restore local variables and credentials. Review disabled headers before sending.';
  return (
    <div className="shrink-0 border-b bg-panel px-4 py-2">
      <FoldGroup
        name="Import details"
        folded
        action={
          <>
            <Button
              size="sm"
              variant="ghost"
              onClick={() =>
                void copy(
                  JSON.stringify(
                    { counts: report.counts, entries: report.entries, relink },
                    null,
                    2,
                  ),
                  'import report',
                )
              }
            >
              Copy report
            </Button>
            <Button size="sm" variant="outline" onClick={undo}>
              Undo import
            </Button>
          </>
        }
      >
        <ul className="max-h-32 overflow-auto text-xs [overflow-wrap:anywhere]">
          {report.details.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
        <p className="text-muted-foreground text-xs">{relink}</p>
      </FoldGroup>
      <p role="status" className="text-muted-foreground text-xs tabular-nums">
        {workspaceCount > 1 && `Undo affects all ${workspaceCount} workspaces. This workspace: `}
        {report.counts}
      </p>
    </div>
  );
}
