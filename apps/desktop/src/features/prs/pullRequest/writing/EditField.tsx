import type { PrDetail, PrDraft } from '@mesa/core';
import { shortPlace } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { editId, type PrWriting } from './usePrWriting';
import { WritingField } from './WritingField';

/** The words of a draft, or of a finding, being changed. */
export function EditField(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'editDraft'>;
  writing: PrWriting;
  draft: PrDraft;
}) {
  const { draft, writing } = props;
  const id = editId(draft.id);
  const [what, label, save] = draft.finding
    ? ['finding', 'Edit it, and it is your comment', 'Save as my comment']
    : ['draft', 'Edit your draft', 'Save draft'];
  return (
    <WritingField
      pr={props.pr}
      id={id}
      name={`Edit ${what} on ${shortPlace(draft)}`}
      label={label}
      placeholder="Your comment"
      initial={draft.body}
      save={save}
      focus={writing.fresh === id}
      onSave={(text) => props.acts.editDraft(draft.id, text)}
      onClose={() => writing.close(id)}
    />
  );
}
