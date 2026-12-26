// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { click, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { ActionDialog } from './ActionDialog';

const button = (label: string) =>
  [...document.querySelectorAll('button')].filter((b) => b.textContent === label).at(-1);
const pressEscape = () =>
  act(async () => {
    (document.activeElement ?? document.body).dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
  });

async function show(props: { setup?: boolean; dirty?: boolean }) {
  function Asked() {
    const [open, setOpen] = useState(true);
    return open ? (
      <ActionDialog
        testId="tide"
        title="Name the tide"
        description="It is shown on the chart."
        submit={{ label: 'Save', testId: 'save', disabled: false }}
        onSubmit={() => {}}
        onCancel={() => setOpen(false)}
        {...props}
      >
        <input id="tide-name" type="text" defaultValue="Neap" />
      </ActionDialog>
    ) : null;
  }
  const byTestId = await renderWithMesa(<Asked />, fakeBridge({}).bridge);
  await act(async () => document.getElementById('tide-name')?.focus());
  return () => byTestId('tide').length > 0;
}

test('Escape closes a form', async () => {
  const untouched = await show({});
  await pressEscape();
  expect(untouched()).toBe(false);
});

test('Escape asks first once something is typed', async () => {
  const typed = await show({});
  await fill('tide-name', 'Spring');
  await pressEscape();
  expect(document.body.textContent).toContain('Discard what you typed?');
  await click(button('Keep editing'));
  expect(typed()).toBe(true);
  await click(button('Cancel'));
  await click(button('Discard'));
  expect(typed()).toBe(false);
});

test('a setup stays on Escape, and its Cancel asks when something would be lost', async () => {
  const setup = await show({ setup: true, dirty: true });
  await pressEscape();
  expect(document.body.textContent).not.toContain('Leave this setup?');
  expect(setup()).toBe(true);
  await click(button('Cancel'));
  await click(button('Leave'));
  expect(setup()).toBe(false);
});
