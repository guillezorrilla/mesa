import type { FoundFile } from '@mesa/core';
import { CommandGroup, CommandItem } from '@/components/ui/command';
import { FoundFileLabel } from '@/features/files/quick/FoundFileLabel';

/** The palette's Files group: what Quick Open finds for the same words. */
export function PaletteFiles(props: {
  files: readonly FoundFile[];
  className?: string;
  onChoose: (file: FoundFile) => void;
}) {
  if (!props.files.length) return null;
  return (
    <CommandGroup heading="Files" className={props.className}>
      {props.files.map((file) => (
        <CommandItem
          key={file.path}
          value={`file:${file.path}`}
          title={file.path}
          data-testid="palette-file"
          onSelect={() => props.onChoose(file)}
          className="rounded-md px-2 py-2"
        >
          <FoundFileLabel file={file} />
        </CommandItem>
      ))}
    </CommandGroup>
  );
}
