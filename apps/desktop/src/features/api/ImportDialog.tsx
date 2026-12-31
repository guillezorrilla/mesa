import type { ApiWorkspace } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { useLatest } from '@/lib/useLatest';
import { ImportDestinations } from './import/ImportDestinations';
import { ImportPreviewPanel } from './import/ImportPreviewPanel';
import { CopyReport } from './import/ImportReceipt';
import { ImportSourceField } from './import/ImportSourceField';
import { batchReport, count, type Migration } from './import/review';
import { useImport } from './import/useImport';
import type { SessionDraft } from './sessionDraft';

export type SharedRequest = { json: string; close: () => void };

type Props = {
  initialText?: string;
  draft?: SessionDraft;
  workspace: ApiWorkspace;
  revision: number;
  workspaces?: ApiWorkspace[];
  add: (items: Migration[]) => void;
  close: () => void;
};

export function ImportDialog({
  workspace: active,
  revision,
  workspaces = [active],
  add,
  close,
  draft,
  initialText,
}: Props) {
  const latest = useLatest({ add, workspaces, revision });
  const [destination, setDestination] = useState(active.id);
  const choices = workspaces.filter((w) => !w.archived);
  const workspace = choices.find((w) => w.id === destination) ?? active;
  const {
    resetChoices,
    selection,
    summaries,
    destinationFor,
    assign,
    pending,
    progress,
    error,
    disabled,
    inspect,
    apply,
    back,
    preview,
    planning,
    retry,
  } = useImport(workspace, revision, draft, workspaces, initialText);
  const first = summaries?.[0];
  const failed = preview?.filter((file) => file.error).length ?? 0;
  const changes =
    summaries?.filter(({ draft }) => draft.collections.length || draft.environments.length) ?? [];
  const replace = changes.some((s) => s.replaced);
  const split = (summaries?.length ?? 0) > 1;
  const rows = summaries?.flatMap((summary) => summary.groups.flatMap((group) => group.rows));
  const selected = rows?.filter((row) => row.outcome !== 'skip').length;
  const merging = rows?.some((row) => row.changes);
  const label = planning
    ? 'Planning...'
    : replace
      ? 'Apply replacements'
      : merging
        ? 'Apply accepted changes'
        : first
          ? changes.length > 1
            ? `Add to ${changes.length} workspaces`
            : 'Add to workspace'
          : 'Preview import';
  return (
    <ActionDialog
      title={
        draft
          ? `Requests from ${draft.project}`
          : preview
            ? 'Review import'
            : selection.mode === 'migration'
              ? 'Migrate from Postman'
              : 'Import requests'
      }
      size={preview || selection.mode === 'migration' ? 'large' : 'medium'}
      testId="api-import"
      description={
        preview
          ? split
            ? 'Review each workspace. Save all applies the whole import together.'
            : `Review drafts for ${first?.workspace.name ?? workspace.name}. Changes stay local until Save all.`
          : selection.files.length > 0
            ? selection.mode === 'migration' || choices.length > 1
              ? 'Review the contents before adding anything to a workspace.'
              : `Preview what will be added to ${workspace.name}.`
            : selection.mode === 'migration'
              ? 'Preview your export locally, then assign files to workspaces.'
              : `Preview a Mesa handoff, OpenAPI, cURL or an export from another API tool in ${workspace.name}.`
      }
      onCancel={close}
      dirty={selection.dirty}
      error={(!preview || first) && error}
      aside={
        !draft &&
        preview && (
          <Button type="button" variant="ghost" disabled={pending} onClick={back}>
            Back
          </Button>
        )
      }
      submit={{
        testId: 'api-import-submit',
        label:
          pending && first
            ? 'Checking revision...'
            : pending
              ? `Reading ${progress} of ${selection.files.length || 1}...`
              : label,
        disabled,
        variant: replace ? 'destructive' : 'default',
      }}
      onSubmit={(form) => {
        if (disabled) return;
        if (!first) return inspect(form);
        apply(form, () => {
          if (
            latest.current.revision !== revision ||
            changes.some(({ workspace }) => !latest.current.workspaces.includes(workspace))
          )
            return false;
          const report = batchReport(summaries ?? []);
          latest.current.add(changes.map(({ workspace, draft }) => ({ workspace, draft, report })));
          close();
          return true;
        });
      }}
    >
      <div className="grid min-w-0 gap-3 text-sm [overflow-wrap:anywhere]">
        <ImportDestinations
          choices={choices}
          workspace={workspace}
          preview={preview}
          assign={assign}
          destinationFor={destinationFor}
          disabled={pending || planning}
          select={(id) => {
            resetChoices();
            setDestination(id);
          }}
        />
        {!preview ? (
          <ImportSourceField {...selection} />
        ) : first ? (
          <div inert={pending} className="grid min-w-0 gap-3">
            {summaries && !planning && (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs text-muted-foreground">
                  {changes.length ? (
                    <strong className="text-foreground tabular-nums">
                      {selected} of {rows?.length} selected
                    </strong>
                  ) : (
                    `Nothing selected. ${merging ? 'Accept a change, choose' : 'Choose'} Copy or go back to change files.`
                  )}
                </span>
                <CopyReport report={batchReport(summaries)} preview />
              </div>
            )}
            {failed > 0 && failed < (preview?.length ?? 0) && (
              <Label>
                <Checkbox
                  checked={first.allowPartial}
                  onCheckedChange={(checked) => first.setAllowPartial(checked === true)}
                />
                Skip {count(failed, 'file')} that could not be imported
              </Label>
            )}
            {summaries?.map((summary) => (
              <section className="grid gap-2" key={summary.workspace.id}>
                {split && <h2 className="font-semibold">{summary.workspace.name}</h2>}
                <ImportPreviewPanel {...summary} />
              </section>
            ))}
          </div>
        ) : error ? (
          <RetryAlert title="Could not plan import" message={error} onRetry={retry} />
        ) : (
          <Working>Planning import</Working>
        )}
        <p className="text-muted-foreground text-xs">
          Remove sensitive data first. Saved definitions, including raw bodies, are stored as plain
          text. Mesa never runs commands or scripts during import.
        </p>
      </div>
    </ActionDialog>
  );
}
