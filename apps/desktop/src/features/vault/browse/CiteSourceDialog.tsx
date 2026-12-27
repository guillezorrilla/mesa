import { BookMarked, CheckCircle2, Circle } from 'lucide-react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { useCitation } from './useCitation';

export function CiteSourceDialog({
  project,
  path,
  version,
  refresh,
}: {
  project: string;
  path: string;
  version: string;
  refresh: () => Promise<void>;
}) {
  const cite = useCitation(project, path, refresh);
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        className="transition-colors"
        onClick={() => cite.show(version)}
      >
        <BookMarked aria-hidden />
        Cite source
      </Button>
      {cite.open && (
        <ActionDialog
          testId="vault-cite"
          title="Cite an imported passage"
          size="medium"
          description="Choose the paragraph that supports this decision. Tidy up checks it after each refresh."
          submit={{
            testId: 'vault-cite-save',
            label: cite.busy ? 'Attaching...' : 'Attach passage',
            disabled: cite.busy || !cite.passages?.[cite.paragraph - 1],
          }}
          onCancel={cite.close}
          onSubmit={cite.save}
          error={cite.error}
        >
          <div className="space-y-4">
            {!cite.items?.length ? (
              <Muted>
                {cite.items ? `Import a page in ${project} first.` : 'Reading imports...'}
              </Muted>
            ) : (
              <Label className="flex-col items-stretch">
                Imported item
                <NativeSelect
                  aria-label="Imported item"
                  value={cite.snapshot}
                  onChange={(e) => cite.choose(e.target.value)}
                >
                  <option value="">Choose an imported item</option>
                  {cite.items.map((item) => (
                    <option key={item.snapshot} value={item.snapshot}>
                      {item.title} ({item.source}, {item.fetched.replace('T', ' ')}) - {item.url}
                    </option>
                  ))}
                </NativeSelect>
              </Label>
            )}
            {cite.snapshot && (
              <div className="flex items-center justify-between gap-2">
                <p className="text-sm font-medium">Supporting passage</p>
                <Muted size="xs" className="truncate" title={cite.snapshot}>
                  {cite.paragraph ? `Paragraph ${cite.paragraph} selected` : 'Choose one'}
                </Muted>
              </div>
            )}
            {cite.passages?.length === 0 && <Muted>No passages in this revision.</Muted>}
            <div className="space-y-2">
              {cite.passages?.map((text, index) => (
                <Button
                  // biome-ignore lint/suspicious/noArrayIndexKey: A passage number identifies text in an immutable snapshot.
                  key={`${cite.snapshot}#${index + 1}`}
                  type="button"
                  variant="outline"
                  aria-pressed={cite.paragraph === index + 1}
                  className="h-auto w-full items-start justify-start gap-3 whitespace-pre-wrap py-3 text-left font-normal leading-relaxed shadow-none transition-colors aria-pressed:border-state-working aria-pressed:bg-state-working/5 [overflow-wrap:anywhere]"
                  onClick={() => cite.setParagraph(index + 1)}
                >
                  {cite.paragraph === index + 1 ? (
                    <CheckCircle2 aria-hidden className="mt-1 text-state-working" />
                  ) : (
                    <Circle aria-hidden className="mt-1 text-muted-foreground" />
                  )}
                  <span className="min-w-0">{text}</span>
                </Button>
              ))}
            </div>
            <Muted size="xs" className="truncate" title={path}>
              Attach to {path}
            </Muted>
          </div>
        </ActionDialog>
      )}
    </>
  );
}
