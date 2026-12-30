import type { ApiWorkspace } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { ImportPreviewPanel } from './import/ImportPreviewPanel';
import { ImportSourceField } from './import/ImportSourceField';
import type { Migration } from './import/review';
import { useImport } from './import/useImport';
import type { SessionDraft } from './sessionDraft';

type Props = {
  draft?: SessionDraft;
  workspace: ApiWorkspace;
  revision: number;
  workspaces?: ApiWorkspace[];
  add: (items: Migration) => void;
  close: () => void;
};

export function ImportDialog({
  workspace: active,
  revision,
  workspaces = [active],
  add,
  close,
  draft,
}: Props) {
  const [destination, setDestination] = useState(active.id);
  const choices = workspaces.filter((w) => !w.archived);
  const workspace = choices.find((w) => w.id === destination) ?? active;
  const {
    resetChoices,
    selection,
    summary,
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
  } = useImport(workspace, revision, draft);
  const label = planning
    ? 'Planning...'
    : summary?.replaced
      ? 'Apply replacements'
      : summary
        ? 'Add to workspace'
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
          ? `Review drafts for ${workspace.name}. Changes stay local until Save all.`
          : `Preview a Mesa handoff, Postman v2, OpenAPI 3 or cURL in ${workspace.name}.`
      }
      onCancel={close}
      dirty={selection.dirty}
      error={(!preview || summary) && error}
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
          pending && summary
            ? 'Checking revision...'
            : pending
              ? `Reading ${progress} of ${selection.files.length || 1}...`
              : label,
        disabled,
        variant: summary?.replaced ? 'destructive' : 'default',
      }}
      onSubmit={(form) => {
        if (disabled) return;
        if (!summary) return inspect(form);
        apply(form, () => {
          add({ workspace, draft: summary.draft, report: summary.report });
          close();
        });
      }}
    >
      <div className="grid min-w-0 gap-3 text-sm [overflow-wrap:anywhere]">
        {choices.length > 1 && (
          <NativeSelect
            aria-label="Destination workspace"
            value={workspace.id}
            disabled={pending || planning}
            onChange={(event) => {
              resetChoices();
              setDestination(event.target.value);
            }}
          >
            {choices.map((w) => (
              <NativeSelectOption key={w.id} value={w.id}>
                {w.name}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        )}
        {!preview ? (
          <ImportSourceField {...selection} />
        ) : summary ? (
          <div inert={pending} className="grid gap-3">
            <ImportPreviewPanel {...summary} workspace={workspace} />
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
