import type { ApiImport, ApiWorkspace } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { ImportPreviewPanel } from './import/ImportPreviewPanel';
import { ImportSourceField } from './import/ImportSourceField';
import { useImport } from './import/useImport';
import type { SessionDraft } from './sessionDraft';

type Props = {
  draft?: SessionDraft;
  workspace: ApiWorkspace;
  add: (items: ApiImport) => void;
  close: () => void;
};

export function ImportDialog({ workspace, add, close, draft }: Props) {
  const { selection, summary, pending, progress, error, disabled, inspect, back } = useImport(
    workspace,
    draft,
  );
  const label = summary ? 'Add to workspace' : 'Preview import';
  return (
    <ActionDialog
      title={
        draft
          ? `Requests from ${draft.project}`
          : summary
            ? 'Review import'
            : `Import into ${workspace.name}`
      }
      size="medium"
      testId="api-import"
      description={
        summary
          ? `Add drafts to ${workspace.name}. Nothing is saved or replaced.`
          : 'Choose a Mesa handoff, Postman 2.1 collection, environment, unzipped dump folder or OpenAPI 3 definition.'
      }
      onCancel={close}
      dirty={!!selection.text}
      error={error}
      aside={
        !draft &&
        summary && (
          <Button type="button" variant="ghost" onClick={back}>
            Back
          </Button>
        )
      }
      submit={{
        testId: 'api-import-submit',
        label: pending ? `Reading ${progress} of ${selection.files.length || 1}...` : label,
        disabled,
      }}
      onSubmit={(form) => {
        if (disabled) return;
        if (!summary) return inspect(form);
        add(summary.draft);
        close();
      }}
    >
      <div className="grid min-w-0 gap-3 text-sm [overflow-wrap:anywhere]">
        {summary ? (
          <ImportPreviewPanel {...summary} workspace={workspace} />
        ) : (
          <ImportSourceField {...selection} />
        )}
        <p className="text-muted-foreground text-xs">
          Remove sensitive data first. Saved definitions, including raw bodies, are stored as plain
          text. Scripts never run during import.
        </p>
      </div>
    </ActionDialog>
  );
}
