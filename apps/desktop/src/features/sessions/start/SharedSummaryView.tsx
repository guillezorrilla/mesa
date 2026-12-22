import type { SharedSummary } from '@mesa/core';
import { agentLabel, counted } from '@mesa/core/browser';
import { CappedList } from '@/components/CappedList';
import { FactList } from '@/components/FactList';

/** What a share holds: whose words these are is said beside it, so they show as plain text only. */
export function SharedSummaryView({ shared }: { shared: SharedSummary }) {
  const { files } = shared;
  return (
    <div data-testid="shared-summary" className="grid gap-2 rounded-lg border p-3 text-sm">
      <FactList
        facts={[
          ['Title', shared.title],
          ['Project', shared.project],
          [
            'Agent',
            [shared.agent && agentLabel(shared.agent), shared.model].filter(Boolean).join(', '),
          ],
          [
            'Turns',
            shared.older > 0
              ? `${shared.turns}, and ${shared.older} older not shared`
              : String(shared.turns),
          ],
          ['Files', files.length ? `${counted(files.length, 'file')} changed` : 'No changes'],
        ]}
      />
      {files.length > 0 && (
        <CappedList
          items={files}
          cap={5}
          noun="files"
          className="grid gap-1 font-mono text-xs text-muted-foreground"
          render={(file) => (
            <li key={file.path} className="flex justify-between gap-3">
              <span className="min-w-0 break-all">{file.path}</span>
              <span className="shrink-0 tabular-nums">
                +{file.added} -{file.removed}
              </span>
            </li>
          )}
        />
      )}
    </div>
  );
}
