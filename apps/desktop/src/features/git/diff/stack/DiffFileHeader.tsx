import { ChevronDown, ChevronRight, ExternalLink } from 'lucide-react';
import type { MouseEvent, ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { Checkbox } from '@/components/ui/checkbox';
import { fileIcon } from '@/features/files/tree/fileIcon';
import { cn } from '@/lib/utils';
import { folderOf, nameOf } from '../../changes/gitChanges';
import type { DiffFile } from '../diffFiles';

/** A file's line at the top of its diff, which stays while its lines pass: what it is, and its actions. */
export function DiffFileHeader(props: {
  file: DiffFile;
  folded: boolean;
  onFold: () => void;
  viewed: boolean;
  onViewed: (viewed: boolean) => void;
  onOpenFile?: ((file: DiffFile, event: MouseEvent) => void) | undefined;
  /** More actions, before Viewed. */
  children?: ReactNode;
}) {
  const { file, folded } = props;
  const [Icon, tone] = fileIcon(file.path);
  const Chevron = folded ? ChevronRight : ChevronDown;
  const folder = folderOf(file.path).slice(0, -1);
  return (
    <header className="@container sticky top-0 z-10 flex h-10 items-center gap-1 border-b bg-card pr-1.5">
      <button
        type="button"
        aria-expanded={!folded}
        title={file.oldPath ? `${file.oldPath} -> ${file.path}` : file.path}
        className="flex h-full min-w-0 flex-1 items-center gap-2 pl-3 text-left text-sm"
        onClick={props.onFold}
      >
        <Chevron aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        <Icon aria-hidden className={cn('size-4 shrink-0', tone)} />
        <span
          className={cn(
            'max-w-full shrink-0 truncate font-medium @max-md:shrink',
            file.status === 'D' && 'line-through decoration-state-failed/60',
          )}
        >
          {nameOf(file.path)}
        </span>
        {folder && (
          <span className="min-w-0 truncate text-xs text-muted-foreground @max-xs:hidden">
            {folder}
          </span>
        )}
      </button>
      {file.added + file.removed > 0 && <Stat added={file.added} removed={file.removed} />}
      {props.children}
      {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is the control. */}
      <label className="ml-1 flex items-center gap-1.5 text-xs text-muted-foreground">
        <Checkbox
          aria-label={`Viewed ${file.path}`}
          checked={props.viewed}
          onCheckedChange={(on) => props.onViewed(on === true)}
        />
        <span aria-hidden className="@max-sm:hidden">
          Viewed
        </span>
      </label>
      {props.onOpenFile && file.status !== 'D' && (
        <IconButton
          label="Open file"
          icon={ExternalLink}
          size="icon-xs"
          onClick={(event) => props.onOpenFile?.(file, event)}
        />
      )}
    </header>
  );
}
