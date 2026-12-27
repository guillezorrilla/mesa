import type { CrewRow, MergePreview } from '@mesa/core';
import { checkText, crewTitle, GENERAL_PROJECT, sessionProjects } from '@mesa/core/browser';
import { GitMerge, RefreshCw } from 'lucide-react';
import { CopyField } from '@/components/controls/CopyField';
import { IconButton } from '@/components/controls/IconButton';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { useMergePreview } from './useMergePreview';

export function MergePreviewPanel({ parent, workers }: { parent: string; workers: CrewRow[] }) {
  const groups = new Map<string, CrewRow[]>();
  for (const worker of workers) {
    if (worker.agent === 'terminal' || worker.pending || worker.project === GENERAL_PROJECT)
      continue;
    for (const project of sessionProjects(worker)) {
      if (worker.takenOver?.some((taken) => taken.project === project)) continue;
      const group = groups.get(project) ?? [];
      group.push(worker);
      groups.set(project, group);
    }
  }
  if (!groups.size) return null;
  return (
    <FoldGroup folded name="Merge preview" className="mx-3 min-w-0 text-xs">
      <Muted size="xs">
        Only committed changes enter the preview. Your checkouts stay in place.
      </Muted>
      {[...groups].map(([project, rows]) => (
        <Repository
          key={JSON.stringify([parent, project])}
          parent={parent}
          project={project}
          rows={rows}
        />
      ))}
    </FoldGroup>
  );
}

function Repository({
  parent,
  project,
  rows,
}: {
  parent: string;
  project: string;
  rows: CrewRow[];
}) {
  const { read, workers, toggle, result, stale, error, busy, preview, cancel } = useMergePreview(
    parent,
    project,
    rows.map((r) => r.id),
  );
  const current = read.data;
  const branch = (id: string) => current?.heads.find((h) => h.id === id)?.branch ?? id;
  return (
    <section
      aria-label={project}
      className="mt-2 grid min-w-0 gap-2 rounded-md border bg-card p-2.5 [overflow-wrap:anywhere]"
    >
      <div className="flex items-center justify-between gap-2">
        <strong>{project}</strong>
        <IconButton
          label="Refresh revisions"
          icon={RefreshCw}
          disabled={busy || read.busy || !workers.length}
          onClick={() => void read.refresh()}
        />
      </div>
      {rows.map((row) => (
        <Label key={row.id} className="min-w-0 text-xs leading-snug">
          <Checkbox
            disabled={busy}
            checked={workers.includes(row.id)}
            onCheckedChange={() => toggle(row.id)}
          />
          <span>
            {crewTitle(row)}
            {workers.includes(row.id) && current && (
              <span className="text-muted-foreground"> / {branch(row.id)}</span>
            )}
          </span>
        </Label>
      ))}
      {read.error ? (
        <ErrorLine>{read.error.message}</ErrorLine>
      ) : !workers.length ? (
        <Muted size="xs">Select a worker</Muted>
      ) : !current ? (
        <Muted size="xs">Reading revisions</Muted>
      ) : (
        <>
          {current.overlaps === null ? (
            <Muted size="xs">Could not compare paths. You can still preview the merge.</Muted>
          ) : current.overlaps.length ? (
            <div>
              <strong>Possible overlap</strong>
              {current.overlaps.map(({ path, workers }) => (
                <p key={path}>
                  <code>{path}</code> - {workers.map(branch).join(', ')}
                </p>
              ))}
            </div>
          ) : (
            <Muted size="xs">No overlapping paths</Muted>
          )}
          {current.stale && <ErrorLine>Heads moved. Refresh revisions.</ErrorLine>}
          <Revisions data={current} />
          <Muted size="xs">{current.notice}</Muted>
        </>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {busy ? (
          <>
            <Spinner className="size-3" />
            Previewing
            {cancel && (
              <Button variant="outline" size="xs" onClick={cancel}>
                Cancel
              </Button>
            )}
          </>
        ) : (
          <>
            <Button
              size="xs"
              variant="outline"
              disabled={!workers.length || !current || !!read.error || current.stale}
              onClick={() => preview(false)}
            >
              <GitMerge aria-hidden />
              Preview merge
            </Button>
            {result?.clean && !stale && (
              <Button size="xs" onClick={() => preview(true)}>
                Run approved check
              </Button>
            )}
          </>
        )}
      </div>
      {error && <ErrorLine>{error}</ErrorLine>}
      <div role="status" className="grid min-w-0 gap-1">
        {stale && result ? (
          <>
            <ErrorLine>Stale preview. Preview the latest revisions again.</ErrorLine>
            {result.clean !== undefined && <Revisions data={result} previous />}
          </>
        ) : result?.conflict ? (
          <ErrorLine>
            Confirmed conflict merging {branch(result.conflict.worker)} into{' '}
            {result.conflict.against.join(' + ')}. Stopped at {result.conflict.paths.join(', ')}
          </ErrorLine>
        ) : (
          result?.clean && <strong className="text-state-done">Clean merge</strong>
        )}
        {result?.check && (
          <>
            <strong>
              {stale
                ? 'Previous check'
                : result.check.ok
                  ? 'Combined check passed'
                  : 'Combined check failed'}
            </strong>
            <code>{result.check.command}</code>
            {result.check.errors.length > 0 && (
              <ErrorLine className="whitespace-pre-wrap">
                {result.check.errors.join('\n')}
              </ErrorLine>
            )}
            <details>
              <summary className="cursor-pointer">Check details and full log path</summary>
              <p className="whitespace-pre-wrap">{checkText(result.check)}</p>
            </details>
            <CopyField value={result.check.log} />
          </>
        )}
      </div>
    </section>
  );
}

function Revisions({ data, previous }: { data: MergePreview; previous?: boolean }) {
  return (
    <>
      {!previous &&
        data.heads.map(
          (h) =>
            h.skipped.length > 0 && (
              <Muted size="xs" key={h.id}>
                Excluded from {h.branch} - {h.skipped.join(', ')}
              </Muted>
            ),
        )}
      <details>
        <summary className="cursor-pointer">
          {previous ? 'Previous revisions' : 'Revisions'} - target {data.heads[0]?.branch}
        </summary>
        {data.heads.map((h) => (
          <p className="mt-1" key={h.id}>
            {h.branch} <code className="break-all">{h.oid}</code>
          </p>
        ))}
      </details>
    </>
  );
}
