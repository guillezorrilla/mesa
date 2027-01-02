import { FileText, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';

/** Files by their names, each with its way out where it has one. */
export const FileChips = <T extends { name: string; path: string }>(props: {
  files: readonly T[];
  onRemove?: (file: T) => void;
}) =>
  props.files.map((file) => (
    <span
      key={file.path}
      title={file.path}
      className="inline-flex max-w-full items-center gap-1 rounded-lg bg-background px-2 text-xs has-[button]:pr-0"
    >
      <FileText aria-hidden className="size-3 shrink-0" />
      <span className="truncate">{file.name}</span>
      {props.onRemove && (
        <IconButton label={`Remove ${file.name}`} icon={X} onClick={() => props.onRemove?.(file)} />
      )}
    </span>
  ));
