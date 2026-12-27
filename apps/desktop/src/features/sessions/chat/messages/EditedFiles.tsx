import { ChevronRight, FileDiff, PanelRight } from 'lucide-react';
import { use } from 'react';
import { Stat } from '@/components/figures/Stat';
import { Button } from '@/components/ui/button';
import { fileIcon } from '@/features/files/tree/fileIcon';
import { nameOf, parentOf } from '@/lib/text/path';
import { cn } from '@/lib/utils';
import { MessageContext } from '../actions/useMessageActions';
import { useRowChoice } from '../reading/reading';
import { EditPreview } from '../work/EditPreview';
import { FileLink } from './FileLink';
import type { TurnFile } from './turnEdits';

const SHOWN = 3;

function FileRow({ file, turn, expanded }: { file: TurnFile; turn: string; expanded?: boolean }) {
  const [open, setOpen] = useRowChoice(
    `${expanded ? 'panel' : 'edit'}:${turn}:${file.path}`,
    !!expanded,
  );
  const [Icon, tone] = fileIcon(file.path);
  const folder = parentOf(file.path).split('/').slice(-2).join('/');
  const name = nameOf(file.path);
  const row = (
    <>
      <Icon aria-hidden className={cn('size-4 shrink-0', tone)} />
      <span className="truncate font-mono text-[13px]">
        <FileLink target={file.path}>{name}</FileLink>
      </span>
      {folder && <span className="truncate text-muted-foreground text-xs">{folder}</span>}
      <Stat added={file.added} removed={file.removed} className="ml-auto" />
    </>
  );
  const line = 'flex min-h-9 min-w-0 items-center gap-2 px-3';
  return (
    <li title={file.path}>
      {file.preview ? (
        <details className="group/edit" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary
            className={cn(
              line,
              'cursor-pointer list-none hover:bg-muted/50 [&::-webkit-details-marker]:hidden',
            )}
          >
            <ChevronRight
              aria-hidden
              className="size-3.5 shrink-0 text-muted-foreground motion-safe:transition-transform group-open/edit:rotate-90"
            />
            {row}
          </summary>
          {open && <EditPreview lines={file.preview.flat()} />}
        </details>
      ) : (
        <div className={cn(line, 'pl-[2.125rem]')}>{row}</div>
      )}
    </li>
  );
}

/** A turn's inline previews only show hunks recorded by the agent. The panel expands every recorded preview. */
export function EditedFiles({
  files,
  turn,
  onSeeAll,
  expanded,
}: {
  turn: string;
  files: TurnFile[];
  onSeeAll?: () => void;
  expanded?: boolean;
}) {
  const seeAll = use(MessageContext)?.tools?.seeAll;
  const show = expanded ? undefined : seeAll ? () => seeAll(turn, files) : onSeeAll;
  const title = `Edited ${files.length} ${files.length === 1 ? 'file' : 'files'}`;
  const sum = (key: 'added' | 'removed') => files.reduce((total, file) => total + file[key], 0);
  return (
    <section aria-label={title} className="overflow-hidden rounded-xl border text-sm">
      <div className="flex min-h-10 flex-wrap items-center gap-x-2 border-b bg-card px-3">
        <FileDiff aria-hidden className="size-4" />
        <h3 className="font-medium">
          {files.length} {files.length === 1 ? 'file' : 'files'} changed
        </h3>
        <Stat added={sum('added')} removed={sum('removed')} />
        {show && (
          <Button variant="ghost" size="xs" className="ml-auto text-state-working" onClick={show}>
            <PanelRight aria-hidden />
            See all
          </Button>
        )}
      </div>
      <ul className="divide-y">
        {files.slice(0, show ? SHOWN : undefined).map((file) => (
          <FileRow expanded={expanded} turn={turn} key={file.path} file={file} />
        ))}
      </ul>
    </section>
  );
}
