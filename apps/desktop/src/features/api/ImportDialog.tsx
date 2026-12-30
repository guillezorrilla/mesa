import type { ApiWorkspace } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { ImportPreviewPanel } from './import/ImportPreviewPanel';
import { ImportSourceField } from './import/ImportSourceField';
import type { Migration } from './import/review';
import { useImport } from './import/useImport';
import type { SessionDraft } from './sessionDraft';

type Props = {
  draft?: SessionDraft;
  workspace: ApiWorkspace;
  add: (items: Migration) => void;
  close: () => void;
};

export function ImportDialog({ workspace, add, close, draft }: Props) {
  const {
    selection,
    summary,
    pending,
    progress,
    error,
    disabled,
    inspect,
    back,
    preview,
    planning,
    retry,
  } = useImport(workspace, draft);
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
            : 'Migrate from Postman'
      }
      size={preview ? 'large' : 'medium'}
      testId="api-import"
      description={
        preview
          ? `Review drafts for ${workspace.name}. Changes stay local until Save all.`
          : `Import Postman v2 collections, environments, globals, extracted folders or OpenAPI 3 into ${workspace.name}.`
      }
      onCancel={close}
      dirty={!!selection.text}
      error={!preview && error}
      aside={
        !draft &&
        preview && (
          <Button type="button" variant="ghost" onClick={back}>
            Back
          </Button>
        )
      }
      submit={{
        testId: 'api-import-submit',
        label: pending ? `Reading ${progress} of ${selection.files.length || 1}...` : label,
        disabled,
        variant: summary?.replaced ? 'destructive' : 'default',
      }}
      onSubmit={(form) => {
        if (disabled) return;
        if (!summary) return inspect(form);
        add({ draft: summary.draft, report: summary.report });
        close();
      }}
    >
      <div className="grid min-w-0 gap-3 text-sm [overflow-wrap:anywhere]">
        {!preview ? (
          <ImportSourceField {...selection} />
        ) : summary ? (
          <ImportPreviewPanel {...summary} />
        ) : error ? (
          <RetryAlert title="Could not plan import" message={error} onRetry={retry} />
        ) : (
          <Working>Planning import</Working>
        )}
        <p className="text-muted-foreground text-xs">
          Remove sensitive data first. Saved definitions, including raw bodies, are stored as plain
          text. Scripts never run during import.
        </p>
      </div>
    </ActionDialog>
  );
}
