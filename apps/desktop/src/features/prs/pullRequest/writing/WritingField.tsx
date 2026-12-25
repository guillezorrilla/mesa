import type { PrDetail } from '@mesa/core';
import { useState } from 'react';
import { NoteField } from '@/features/git/diff/notes/NoteField';
import { useAct } from '@/lib/calls/useAct';
import type { LinesPlace } from '@/lib/client/projects/prs';
import { useKeptText } from './useKeptText';

/**
 * A field on the pull request whose words are kept: Esc puts it away with them, Cancel drops them,
 * and a save that fails says why under them.
 */
export function WritingField(props: {
  pr: PrDetail;
  /** Its name among the pull request's fields. */
  id: string;
  /** Names it for readers. */
  name: string;
  label: string;
  placeholder: string;
  initial?: string;
  save: string;
  hint?: string;
  focus: boolean;
  /** The lines it is on, for a comment. */
  place?: LinesPlace;
  /** Not to be saved yet, and why it cannot be. */
  waits?: boolean;
  refused?: string;
  /** Resolves to why it was not saved, or nothing once it was. */
  onSave: (text: string) => Promise<string | undefined>;
  onClose: () => void;
}) {
  const [text, keep] = useKeptText(props.pr, props.id, props.initial);
  const [failed, setFailed] = useState<string>();
  const { act, acting } = useAct();
  const drop = () => {
    keep(undefined);
    props.onClose();
  };
  return (
    <NoteField
      name={props.name}
      label={props.label}
      placeholder={props.placeholder}
      save={props.save}
      hint={props.hint}
      focus={props.focus}
      initial={text}
      onText={keep}
      busy={acting}
      held={props.waits || props.refused !== undefined}
      failed={props.refused ?? failed}
      onCancel={drop}
      onClose={props.onClose}
      onSave={(words) =>
        void act(async () => {
          setFailed(undefined);
          const why = await props.onSave(words);
          if (why === undefined) drop();
          else setFailed(why);
          return undefined;
        })
      }
    />
  );
}
