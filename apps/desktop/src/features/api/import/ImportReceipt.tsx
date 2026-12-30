import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { useCopyText } from '@/lib/calls/useCopyText';
import type { ImportReport } from './review';

const relink =
  'Set local variables, choose authorization and review disabled headers before sending. Request access to missing exports from their owner.';

export function CopyReport({
  report,
  preview = false,
}: {
  report: ImportReport;
  preview?: boolean;
}) {
  const copy = useCopyText();
  return (
    <Button
      size="sm"
      type="button"
      variant="ghost"
      onClick={() =>
        void copy(
          JSON.stringify(
            {
              phase: preview ? 'Preview' : 'Added to drafts',
              counts: report.counts,
              entries: report.entries,
              relink,
            },
            null,
            2,
          ),
          'import report',
        )
      }
    >
      {preview ? 'Copy preview report' : 'Copy report'}
    </Button>
  );
}

export function ImportReceipt({
  report,
  undo,
  workspaceCount,
}: {
  report: ImportReport;
  undo: () => void;
  workspaceCount: number;
}) {
  return (
    <div className="shrink-0 border-b bg-panel px-4 py-2">
      <FoldGroup
        name="Import details"
        folded
        action={
          <>
            <CopyReport report={report} />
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
        {workspaceCount > 1 && `Undo affects all ${workspaceCount} workspaces. Import report: `}
        {report.counts}
      </p>
    </div>
  );
}
