import { act } from 'react';
import { beforeAll } from 'vitest';
import { loadMonaco } from '@/features/files/editor/monaco/loadMonaco';

// Monaco is some thousand modules to compile on a cold machine, too many for one test's time.
beforeAll(async () => void (await loadMonaco()), 120_000);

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
