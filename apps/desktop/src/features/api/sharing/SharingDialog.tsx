import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import type { Studio } from '../useStudio';
import { HandoffFields, locationFields } from './HandoffFields';
import { useSharing } from './useSharing';

type Props = { studio: Studio; restore: () => void };

export function SharingDialog({ studio, close, restore }: Props & { close: () => void }) {
  const s = useSharing(studio);
  const { workspace, revision } = studio;
  const reason = studio.workspaceDirty
    ? 'Save changes before exporting.'
    : !workspace.collections.length
      ? 'Add a collection before exporting.'
      : '';
  return (
    <ActionDialog
      title={s.preview ? 'Review handoff' : 'Workspace handoff'}
      size="large"
      testId="api-sharing"
      description={`${workspace.name}, saved revision ${revision}. Copy JSON for local review or restore an earlier file through Import.`}
      error={s.error}
      cancel={s.created ? 'Done' : 'Close'}
      kept={s.created}
      finished={s.created}
      onCancel={() => {
        if (!s.pending) close();
      }}
      aside={
        s.preview ? (
          <Button
            type="button"
            variant="ghost"
            disabled={s.pending}
            onClick={s.back}
            className="transition-none focus-visible:ring-inset active:bg-picked"
          >
            Back
          </Button>
        ) : (
          <Button
            type="button"
            variant="ghost"
            disabled={s.pending}
            onClick={() => {
              close();
              restore();
            }}
          >
            Restore from file
          </Button>
        )
      }
      submit={{
        testId: 'api-handoff-submit',
        label: s.created
          ? 'Done'
          : s.pending
            ? 'Preparing...'
            : s.preview
              ? s.destination
                ? 'Create file'
                : 'Copy JSON'
              : 'Preview handoff',
        disabled: s.disabled,
      }}
      onSubmit={s.created ? close : s.submit}
    >
      {s.created && (
        <p role="status" className="text-sm">
          Created the file. Review it in Git before committing.
        </p>
      )}
      {s.preview ? (
        <>
          <p className="text-sm">
            Check names and paths for private details.{' '}
            {s.destination ? (
              <span className="break-all">
                Destination: {s.destination.repository}/{s.destination.file}
              </span>
            ) : (
              <>
                Save the copy as <code>workspace.mesa-api.json</code> to review it in the Git panel.
              </>
            )}
          </p>
          <Textarea
            readOnly
            aria-label="Handoff JSON"
            value={JSON.stringify(s.preview, null, 2)}
            className="h-80 bg-panel font-mono text-xs"
          />
        </>
      ) : (
        <div className="grid gap-4 text-sm">
          <p>
            Includes collection and request names, methods, variable names and template references.
            Values, environments, request examples and history stay here. Disabled headers are left
            out, so turn restored ones on first to keep them.
          </p>
          <Label className="grid gap-2">
            Author label
            <Input
              className="transition-none focus-visible:bg-panel active:bg-panel disabled:cursor-not-allowed"
              aria-label="Author label"
              value={s.author}
              disabled={s.pending}
              maxLength={80}
              placeholder="Name shown during review"
              onChange={(event) => s.setAuthor(event.target.value)}
            />
          </Label>
          <fieldset disabled={s.pending} className="grid min-w-0 gap-2">
            <legend className="mb-2 font-medium">Collections to share</legend>
            {workspace.collections.map((c) => (
              <Label key={c.id} className="min-w-0 leading-snug">
                <Checkbox
                  disabled={!s.supported.has(c.id)}
                  checked={s.selected.includes(c.id)}
                  onCheckedChange={(checked) =>
                    s.setSelected(
                      checked === true
                        ? [...s.selected, c.id]
                        : s.selected.filter((id) => id !== c.id),
                    )
                  }
                />
                <span className="min-w-0 [overflow-wrap:anywhere]">
                  {c.name} ({c.requests.length})
                  {!s.supported.has(c.id) ? (
                    <span className="block text-muted-foreground text-xs font-normal">
                      Only HTTP templates and built-in lodash.get captures without response checks
                      can be shared.
                    </span>
                  ) : (
                    c.requests.some((r) => r.runnerHooks?.output) && (
                      <span className="block text-muted-foreground text-xs font-normal">
                        Includes lodash.get response paths and variable names
                      </span>
                    )
                  )}
                </span>
              </Label>
            ))}
          </fieldset>
          <Label>
            <Checkbox
              checked={!!s.destination}
              disabled={s.pending}
              onCheckedChange={(checked) =>
                s.setDestination(checked === true ? locationFields : undefined)
              }
            />
            Create a new file in a Git checkout
          </Label>
          {s.destination && (
            <HandoffFields
              location={s.destination}
              change={s.setDestination}
              disabled={s.pending}
            />
          )}
          <div className="grid gap-1 rounded-md border bg-panel p-3">
            <Label>
              <Checkbox
                checked={s.includePaths}
                disabled={s.pending}
                onCheckedChange={(checked) => s.setIncludePaths(checked === true)}
              />
              Include literal path segments
            </Label>
            <p className="text-xs text-muted-foreground">
              Paths can contain customer IDs or keys. Hosts and query values are always removed.
            </p>
          </div>
          {reason && <p className="text-muted-foreground">{reason}</p>}
        </div>
      )}
    </ActionDialog>
  );
}
