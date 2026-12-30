import type { ReactNode } from 'react';
import { NoteField } from '@/features/git/diff/notes/NoteField';
import type { PrRef } from '@/lib/client/projects/prs';
import { useKeptText } from './useKeptText';
import { useSave } from './useSave';

/**
 * A field on the pull request whose words are kept: Esc puts it away with them, Cancel drops them,
 * and a save that fails says why under them.
 */
export function WritingField(props: {
  pr: PrRef;
  /** Its name among the pull request's fields. */
  id: string;
  /** Names it for readers. */
  name: string;
  label: string;
  choice?: ReactNode;
  placeholder: string;
  initial?: string;
  save: string;
  /** What its button's arrow opens. */
  saveMenu?: ReactNode;
  hint?: string;
  /** In a card already. */
  bare?: boolean;
  focus: boolean;
  /** Not to be saved yet. */
  waits?: boolean;
  /** Why it cannot be saved as it is. */
  refused?: ReactNode;
  /** Resolves to why it was not saved, blank when it was stopped, or nothing once it was. */
  onSave: (text: string, stopped: AbortSignal) => Promise<string | undefined>;
  /** `onSave` ends when it is told to stop, which Cancel does meanwhile. */
  stops?: boolean;
  onClose: () => void;
  /** Esc, for a field that is more than its words; else it closes. */
  onAway?: () => void;
}) {
  const [text, keep] = useKeptText(props.pr, props.id, props.initial);
  const save = useSave(props.pr, props.id);
  const drop = () => {
    save.clear();
    keep(undefined);
    props.onClose();
  };
  return (
    <NoteField
      name={props.name}
      label={props.label}
      choice={props.choice}
      placeholder={props.placeholder}
      save={props.save}
      saveMenu={props.saveMenu}
      hint={props.hint}
      bare={props.bare}
      focus={props.focus}
      initial={text}
      onText={keep}
      busy={save.busy}
      held={props.waits || Boolean(props.refused)}
      failed={props.refused ?? save.failed}
      onStop={props.stops ? save.stop : undefined}
      onCancel={drop}
      onClose={props.onAway ?? props.onClose}
      onSave={(words) => void save.run((stopped) => props.onSave(words, stopped), drop)}
    />
  );
}
