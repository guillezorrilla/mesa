// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { button, click, fakeBridge, focusBack, renderWithMesa } from '@/lib/testing';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from './dialog';

function Page() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open
      </button>
      <button type="button">Other</button>
      {open && (
        <Dialog open onOpenChange={setOpen}>
          <DialogContent>
            <DialogTitle>Tide</DialogTitle>
            <DialogDescription>High at noon.</DialogDescription>
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}

const opened = async () => {
  await renderWithMesa(<Page />, fakeBridge().bridge);
  await act(async () => button('Open')?.focus());
  await click(button('Open'));
  expect(document.activeElement?.closest('[role="dialog"]')).toBeTruthy();
};

test('a closed dialog gives the focus back to what opened it', async () => {
  await opened();
  await click(button('Close'));
  await focusBack();
  expect(document.activeElement).toBe(button('Open'));
});

test('a closed dialog leaves the focus where it went since', async () => {
  await opened();
  // In one go: the dialog gives its focus back a tick after it closes.
  act(() => {
    button('Close')?.click();
  });
  button('Other')?.focus();
  await focusBack();
  expect(document.activeElement).toBe(button('Other'));
});
