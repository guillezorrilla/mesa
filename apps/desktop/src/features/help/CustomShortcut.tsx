import type { Shortcuts } from '@mesa/core';
import { Pencil } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { ShortcutRow } from './ShortcutRow';
import { useRecordShortcut } from './useRecordShortcut';

/** A profile shortcut: its pencil records the next combination, refused if invalid or taken. */
export function CustomShortcut(props: {
  name: keyof Shortcuts;
  label: string;
  shortcuts: Shortcuts;
  recording: boolean;
  onRecording: (on: boolean) => void;
  onChanged: () => void;
}) {
  const { error, acting, record, start } = useRecordShortcut(props);
  return (
    <div>
      <ShortcutRow label={props.label} shortcut={props.shortcuts[props.name]}>
        {props.recording ? (
          <button
            type="button"
            data-testid={`shortcut-${props.name}`}
            // biome-ignore lint/a11y/noAutofocus: recording starts where the pencil was pressed.
            autoFocus
            className="rounded border border-state-working px-2 py-0.5 text-xs text-state-working"
            onKeyDown={record}
            onBlur={() => props.onRecording(false)}
          >
            Press keys...
          </button>
        ) : (
          <IconButton
            label={`Customize ${props.label}`}
            icon={Pencil}
            size="icon-xs"
            disabled={acting}
            className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
            onClick={start}
          />
        )}
      </ShortcutRow>
      {error && <ErrorLine className="pb-2 text-xs">{error}</ErrorLine>}
    </div>
  );
}
