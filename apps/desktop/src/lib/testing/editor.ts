import { act } from 'react';
import { loadMonaco } from '@/features/files/editor/monaco/loadMonaco';

/** The one code editor shown, once Monaco is there. */
export async function shownEditor() {
  const monaco = await act(loadMonaco);
  await act(async () => {});
  const [editor] = monaco.editor.getEditors();
  const model = editor?.getModel();
  if (!editor || !model) throw new Error('no code editor is shown');
  return {
    editor,
    text: () => model.getValue(),
    line: () => editor.getPosition()?.lineNumber,
    /** Types over the whole text, as one edit. */
    type: (text: string) =>
      act(
        async () => void editor.executeEdits('test', [{ range: model.getFullModelRange(), text }]),
      ),
  };
}
