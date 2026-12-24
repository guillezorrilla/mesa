import { Eye, MessageSquarePlus } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { isHtml } from '@/features/files/isHtml';
import { DiffFileSection, type StackedFile } from '@/features/git/diff/stack/DiffFileSection';
import { useWholeFile } from '@/features/git/diff/stack/useWholeFile';
import type { DiffNotes } from './useDiffNotes';
import { useLineNotes } from './useLineNotes';

/** One file of a session's changes with its review notes, and what writes one on a line or on the file. */
export function NotedFile({
  notes,
  readWhole,
  onPreview,
  ...section
}: StackedFile & {
  notes: DiffNotes;
  /** Shows an HTML file as its page. */
  onPreview?: (path: string) => void;
}) {
  const lines = useWholeFile(section.file, readWhole);
  const { slots, before, addFileNote } = useLineNotes(section.file.path, lines.rows, notes);
  const { path, status } = section.file;
  return (
    <DiffFileSection
      {...section}
      {...lines}
      slots={slots}
      before={before}
      actions={
        <>
          {onPreview && isHtml(path) && status !== 'D' && (
            <IconButton
              label="Open preview"
              icon={Eye}
              size="icon-xs"
              onClick={() => onPreview(path)}
            />
          )}
          <IconButton
            label="Add file note"
            icon={MessageSquarePlus}
            size="icon-xs"
            onClick={() => {
              if (section.folded) section.onFold();
              addFileNote();
            }}
          />
        </>
      }
    />
  );
}
