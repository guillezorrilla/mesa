import { FileText } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { FileEditor } from '@/features/files/editor/FileEditor';
import { useInstructionFiles } from './useInstructionFiles';

/** Existing provider instruction files, edited only through the same checked file path as Files. */
export function InstructionsPanel(props: {
  project: string;
  onDirtyChange: (dirty: boolean) => void;
}) {
  const files = useInstructionFiles(props);
  const { acting, filter, visible, selected, opened, draft, dirty } = files;
  return (
    <section data-testid="instructions-workspace" className="space-y-5">
      <div>
        <h3 className="text-base font-semibold">Instructions</h3>
        <Muted size="xs">Native instruction files from your project, profile, and providers.</Muted>
      </div>
      <fieldset className="flex gap-1">
        <legend className="sr-only">Instruction file scope</legend>
        {(['all', 'global', 'project'] as const).map((scope) => (
          <Button
            key={scope}
            size="sm"
            variant={filter === scope ? 'secondary' : 'ghost'}
            onClick={() => files.setFilter(scope)}
            className="capitalize"
          >
            {scope}
          </Button>
        ))}
      </fieldset>
      <div className="grid gap-3 md:grid-cols-2">
        {visible.map((row) => (
          <button
            key={row.id}
            type="button"
            disabled={dirty}
            onClick={() => void files.open(row)}
            className="rounded-lg text-left focus-visible:outline-2 focus-visible:outline-ring disabled:opacity-50"
          >
            <Card className={selected?.id === row.id ? 'border-ring' : 'hover:border-ring/70'}>
              <CardContent className="space-y-2 p-4">
                <div className="flex items-center gap-2">
                  <FileText aria-hidden className="size-4 text-muted-foreground" />
                  <span className="min-w-0 flex-1 truncate font-medium">{row.name}</span>
                  <Badge variant="outline" className="capitalize">
                    {row.scope}
                  </Badge>
                </div>
                <Muted size="xs" className="truncate">
                  {row.path}
                </Muted>
                <Muted size="xs">{row.providers.join(', ')}</Muted>
              </CardContent>
            </Card>
          </button>
        ))}
      </div>
      {visible.length === 0 && <Muted>No instruction files found.</Muted>}
      {selected && opened && (
        <section
          className="space-y-3 rounded-lg border bg-card/35 p-4"
          aria-label="Instruction file details"
        >
          <div className="flex items-center gap-2">
            <h4 className="min-w-0 flex-1 truncate font-medium">{selected.name}</h4>
            {selected.writable && dirty && (
              <Button size="sm" variant="ghost" onClick={files.discard}>
                Discard
              </Button>
            )}
            {selected.writable && (
              <Button size="sm" disabled={acting || !dirty} onClick={() => void files.save()}>
                Save
              </Button>
            )}
          </div>
          <Muted size="xs" className="break-all">
            {selected.path}
          </Muted>
          {selected.readOnlyReason && (
            <p className="text-xs">Read-only: {selected.readOnlyReason}</p>
          )}
          <FileEditor
            key={selected.id}
            path={selected.name}
            value={draft}
            onChange={files.setDraft}
            readOnly={!selected.writable}
          />
        </section>
      )}
    </section>
  );
}
