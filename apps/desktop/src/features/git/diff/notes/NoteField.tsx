import { type ReactNode, useEffect, useRef, useState } from 'react';
import { SplitButton } from '@/components/controls/SplitButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Kbd } from '@/components/text/Kbd';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';

/**
 * Where a note on lines of a diff is written: Cmd-Enter saves, Esc closes; a blank one cannot be
 * saved. Its words stay as they are while it is `busy`, and after a save that `failed`.
 */
export function NoteField(props: {
  /** Names it for readers: `Note on line 3`. */
  name: string;
  /** What it is on, at its top: `Line 3`, `Lines 3-5`, `File`. */
  label: string;
  /** Without a box and that top line, as it is in a card that says both. */
  bare?: boolean;
  /** At the end of that line: what else it can be. */
  choice?: ReactNode;
  placeholder: string;
  initial?: string;
  /** What its button says. */
  save?: string;
  /** Who else it can go to, behind an arrow on its button. */
  saveMenu?: ReactNode;
  /** At the start of its last line. */
  hint?: string;
  busy: boolean;
  /** Its words can be written, but not saved now. */
  held?: boolean;
  /** Why the last save did not go through, or one cannot. */
  failed?: ReactNode;
  /** Takes the keyboard as it shows; it does unless told not to. */
  focus?: boolean;
  /** Told of each change of the words. */
  onText?: (text: string) => void;
  onSave: (text: string) => void;
  /** What Cancel does while it is `busy`; without it there is only waiting. */
  onStop?: () => void;
  onCancel: () => void;
  /** Esc, where that is not the same as Cancel. */
  onClose?: () => void;
}) {
  const { busy, focus = true, onClose = props.onCancel } = props;
  const [text, setText] = useState(props.initial ?? '');
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (!focus || !box.current) return;
    box.current.focus();
    // After the words it already has.
    box.current.setSelectionRange(box.current.value.length, box.current.value.length);
  }, [focus]);
  const canSave = text.trim() !== '' && !busy && !props.held;
  const save = () => {
    if (canSave) props.onSave(text);
  };
  const words = (
    <>
      {props.save ?? 'Save'} <Kbd>⌘↵</Kbd>
    </>
  );
  return (
    <div
      className={cn(
        'grid gap-2.5 font-sans',
        !props.bare && 'my-3 max-w-3xl rounded-lg border bg-card p-3 shadow-sm',
      )}
    >
      {!props.bare && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="min-w-0 break-words font-semibold text-[13px]">{props.label}</p>
          {props.choice}
        </div>
      )}
      <Textarea
        ref={box}
        aria-label={props.name}
        placeholder={props.placeholder}
        value={text}
        readOnly={busy}
        className="max-h-60 min-h-20 bg-background text-sm focus-visible:border-foreground/40 focus-visible:ring-0 dark:bg-background"
        onChange={(event) => {
          setText(event.target.value);
          props.onText?.(event.target.value);
        }}
        onKeyDown={(event) => {
          // The diff's own keys (j, k, Escape) stay out of a note being written.
          event.stopPropagation();
          if (event.key === 'Enter' && event.metaKey) save();
          if (event.key === 'Escape' && !busy) onClose();
        }}
      />
      <ErrorLine>{props.failed}</ErrorLine>
      <div className="flex flex-wrap items-center justify-end gap-2">
        <span className="mr-auto min-w-0 text-muted-foreground text-xs">{props.hint}</span>
        <Button
          size="sm"
          variant="outline"
          disabled={busy && !props.onStop}
          onClick={busy ? props.onStop : props.onCancel}
        >
          Cancel
        </Button>
        {props.saveMenu ? (
          <SplitButton
            menuLabel="Choose who to ask"
            menu={props.saveMenu}
            disabled={busy}
            blocked={!canSave}
            onClick={save}
          >
            {words}
          </SplitButton>
        ) : (
          <Button size="sm" disabled={!canSave} onClick={save}>
            {words}
          </Button>
        )}
      </div>
    </div>
  );
}
