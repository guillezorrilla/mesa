import { ChevronRight, FileDiff, PanelRight } from 'lucide-react';
import { Stat } from '@/components/figures/Stat';
import { Button } from '@/components/ui/button';
import { fileIcon } from '@/features/files/tree/fileIcon';
import { nameOf, parentOf } from '@/lib/text/path';
import { cn } from '@/lib/utils';
import { EditPreview } from '../work/ToolDetails';
import { FileLink } from './FileLink';
import type { TurnFile } from './turnEdits';

const SHOWN = 3;

function FileRow({ file }: { file: TurnFile }) {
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
        <details className="group/edit">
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
          <EditPreview lines={file.preview} />
        </details>
      ) : (
        <div className={cn(line, 'pl-[2.125rem]')}>{row}</div>
      )}
    </li>
  );
}

/** A turn's inline previews only show hunks recorded by the agent. See all opens Mesa's full diff. */
export function EditedFiles({ files, onSeeAll }: { files: TurnFile[]; onSeeAll?: () => void }) {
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
        {onSeeAll && (
          <Button
            variant="ghost"
            size="xs"
            className="ml-auto text-state-working"
            onClick={onSeeAll}
          >
            <PanelRight aria-hidden />
            See all
          </Button>
        )}
      </div>
      <ul className="divide-y">
        {files.slice(0, onSeeAll ? SHOWN : undefined).map((file) => (
          <FileRow key={file.path} file={file} />
        ))}
      </ul>
    </section>
  );
}
