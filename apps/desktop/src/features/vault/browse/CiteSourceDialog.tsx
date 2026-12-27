import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { useCitation } from './useCitation';

export function CiteSourceDialog({
  project,
  path,
  refresh,
}: {
  project: string;
  path: string;
  refresh: () => Promise<void>;
}) {
  const cite = useCitation(project, path, refresh);
  return (
    <>
      <Button size="sm" variant="outline" onClick={cite.show}>
        Cite source
      </Button>
      {cite.open && (
        <ActionDialog
          testId="vault-cite"
          title="Cite an imported passage"
          size="medium"
          description={`Keep this revision with ${path} and check its passage in Tidy up.`}
          submit={{
            testId: 'vault-cite-save',
            label: cite.busy ? 'Attaching...' : 'Attach passage',
            disabled: cite.busy || !cite.passages?.[cite.paragraph - 1],
          }}
          onCancel={cite.close}
          onSubmit={cite.save}
          error={cite.error}
        >
          <div className="space-y-3">
            {!cite.items?.length ? (
              <Muted>
                {cite.items ? `Import a page in ${project} first.` : 'Reading imports...'}
              </Muted>
            ) : (
              <NativeSelect
                aria-label="Imported item"
                value={cite.snapshot}
                onChange={(e) => cite.choose(e.target.value)}
              >
                <option value="">Choose an imported item</option>
                {cite.items.map((item) => (
                  <option key={item.snapshot} value={item.snapshot}>
                    {item.title} ({item.fetched})
                  </option>
                ))}
              </NativeSelect>
            )}
            {cite.snapshot && (
              <Muted size="xs" className="break-all">
                {cite.snapshot}
              </Muted>
            )}
            {cite.passages?.length === 0 && <Muted>No passages in this revision.</Muted>}
            {cite.passages?.map((text, index) => (
              <Button
                // biome-ignore lint/suspicious/noArrayIndexKey: A passage number identifies text in an immutable snapshot.
                key={`${cite.snapshot}#${index + 1}`}
                type="button"
                variant={cite.paragraph === index + 1 ? 'secondary' : 'outline'}
                aria-pressed={cite.paragraph === index + 1}
                className="h-auto w-full justify-start whitespace-pre-wrap py-2 text-left font-normal [overflow-wrap:anywhere]"
                onClick={() => cite.setParagraph(index + 1)}
              >
                <span className="text-muted-foreground">{index + 1}</span>
                {text}
              </Button>
            ))}
          </div>
        </ActionDialog>
      )}
    </>
  );
}
