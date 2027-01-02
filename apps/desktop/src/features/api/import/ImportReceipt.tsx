import { Undo2 } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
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
      className={preview ? 'text-muted-foreground text-xs' : undefined}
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
  pending,
}: {
  report: ImportReport;
  undo: () => void;
  workspaceCount: number;
  pending: boolean;
}) {
  const [open, setOpen] = useState(false);
  const scope = workspaceCount > 1 ? `Undo affects all ${workspaceCount} workspaces.` : '';
  const actions = (
    <div className="flex flex-wrap items-center gap-2">
      {report.entries.length > 0 && <CopyReport report={report} />}
      <Button
        size="sm"
        variant="outline"
        disabled={pending}
        onClick={() => {
          setOpen(false);
          undo();
        }}
      >
        <Undo2 /> Undo import
      </Button>
    </div>
  );
  return (
    <div className="shrink-0 border-b bg-panel px-4 py-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Button size="sm" variant="ghost" aria-haspopup="dialog" onClick={() => setOpen(true)}>
          {report.entries.length ? 'Import details' : 'Saved import'}
        </Button>
        {!open && actions}
      </div>
      <p role="status" className="line-clamp-2 text-muted-foreground text-xs tabular-nums">
        {scope} {report.counts}
      </p>
      {open && (
        <ActionDialog
          size="large"
          title="Import report"
          description={`Save all keeps undo for the latest import. Undo before editing imported items. ${scope}`}
          testId="api-import-report"
          finished
          onCancel={() => setOpen(false)}
          submit={{ label: 'Done', testId: 'api-import-done', disabled: false }}
          aside={actions}
        >
          <p className="text-sm font-medium tabular-nums">{report.counts}</p>
          {report.details.length > 0 && (
            <ul className="grid gap-3 whitespace-pre-wrap rounded-md bg-panel p-3 font-mono text-xs [overflow-wrap:anywhere]">
              {report.details.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
          <p className="text-muted-foreground text-sm">{relink}</p>
        </ActionDialog>
      )}
    </div>
  );
}
