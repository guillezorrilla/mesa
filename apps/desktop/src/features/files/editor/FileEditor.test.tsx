// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { button, click, fakeBridge, renderWithMesa, shownEditor } from '@/lib/testing';
import { FileEditor } from './FileEditor';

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
