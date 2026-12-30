import { FileOutput } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { usePlace } from '@/lib/place/usePlace';
import type { Studio } from '../useStudio';
import { useSharing } from './useSharing';

type Props = { studio: Studio; restore: () => void };

export function SharingButton({ studio, restore }: Props) {
  const [open, setOpen] = useState(false);
  const { machine } = usePlace();
  if (machine) return null;
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        className="transition-none focus-visible:ring-2 focus-visible:ring-inset active:bg-accent"
        onClick={() => setOpen(true)}
      >
        <FileOutput aria-hidden /> Handoff
      </Button>
      {open && <SharingDialog studio={studio} restore={restore} close={() => setOpen(false)} />}
    </>
  );
}

function SharingDialog({ studio, close, restore }: Props & { close: () => void }) {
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
      cancel="Close"
      onCancel={close}
      aside={
        s.preview ? (
          <Button type="button" variant="ghost" onClick={s.back}>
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
        label: s.pending ? 'Preparing...' : s.preview ? 'Copy JSON' : 'Preview handoff',
        disabled: s.disabled,
      }}
      onSubmit={s.submit}
    >
      {s.preview ? (
        <>
          <p className="text-sm">
            Check names and paths for private details. Save the copy as{' '}
            <code>workspace.mesa-api.json</code> to review it in the Git panel.
          </p>
          <Textarea
            readOnly
            aria-label="Handoff JSON"
            value={s.preview}
            className="h-80 bg-panel font-mono text-xs"
          />
        </>
      ) : (
        <div className="grid gap-4 text-sm">
          <p>
            Includes collection and request names, methods, variable names and template references.
            Values, environments, request examples and history stay here.
          </p>
          <Label className="grid gap-2">
            Author label
            <Input
              className="disabled:cursor-not-allowed"
              aria-label="Author label"
              value={s.author}
              disabled={s.pending}
              maxLength={80}
              placeholder="Name shown during review"
              onChange={(event) => s.setAuthor(event.target.value)}
            />
          </Label>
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
