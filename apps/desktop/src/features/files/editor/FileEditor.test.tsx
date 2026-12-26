// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { button, click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { FileEditor } from './FileEditor';

test('mixed line endings are no edit, and stay as they are through one', async () => {
  const typed: string[] = [];
  const { bridge } = fakeBridge();
  await renderWithMesa(
    <FileEditor
      path="draft.txt"
      value={'one\r\ntwo\nthree'}
      onChange={(text) => typed.push(text)}
    />,
    bridge,
  );
  const { editor } = await shownEditor();
  expect(typed).toEqual([]);
  const range = { startLineNumber: 3, startColumn: 1, endLineNumber: 3, endColumn: 6 };
  await act(async () => void editor.executeEdits('test', [{ range, text: 'four' }]));
  expect(typed).toEqual(['one\r\ntwo\nfour']);
});

test('a page reads what is typed and can put another text there', async () => {
  function Page() {
    const [value, setValue] = useState('first');
    return (
      <>
        <button type="button" onClick={() => setValue('first')}>
          Discard
        </button>
        <output>{value}</output>
        <FileEditor path="draft.txt" value={value} onChange={setValue} />
      </>
    );
  }
  const { bridge } = fakeBridge();
  await renderWithMesa(<Page />, bridge);
  const { type, text } = await shownEditor();
  await type('unsaved');
  expect(document.querySelector('output')?.textContent).toBe('unsaved');
  await click(button('Discard'));
  await act(async () => {});
  expect(text()).toBe('first');
});
