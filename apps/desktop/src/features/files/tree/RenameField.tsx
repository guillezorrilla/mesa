import { useEffect, useRef } from 'react';
import { Input } from '@/components/ui/input';
import { nameOf } from '@/features/git/changes/gitChanges';
import { nameIndent } from './FileRow';
import type { TreeRow } from './treeRows';

/** A row's name while it is changed in place: Enter keeps it, Escape or leaving the field does not. */
export function RenameField(props: {
  row: TreeRow;
  busy: boolean;
  onRename: (name: string) => void;
  onCancel: () => void;
}) {
  const { path, entry, depth } = props.row;
  const name = nameOf(path);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    // The name without its extension, as Finder picks it out.
    const dot = entry.kind === 'file' ? name.lastIndexOf('.') : -1;
    field.current?.focus();
    field.current?.setSelectionRange(0, dot > 0 ? dot : name.length);
  }, [entry.kind, name]);
  return (
    <form
      className="py-0.5 pr-2"
      style={{ paddingLeft: nameIndent(depth) }}
      onSubmit={(event) => {
        event.preventDefault();
        const next = field.current?.value.trim();
        if (props.busy) return;
        if (next && next !== name) props.onRename(next);
        else props.onCancel();
      }}
    >
      <Input
        ref={field}
        aria-label={`New name of ${path}`}
        size="sm"
        defaultValue={name}
        spellCheck={false}
        onBlur={() => !props.busy && props.onCancel()}
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return;
          event.stopPropagation();
          props.onCancel();
        }}
      />
    </form>
  );
}
