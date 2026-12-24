// @vitest-environment happy-dom
import { useState } from 'react';
import { expect, test } from 'vitest';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { click, fakeBridge, fill, press, renderWithMesa } from '@/lib/testing';
import { PickerField } from './PickerField';

const item = (name: string) => ({ value: name, name });

/** Two groups with cove picked and pier recent, in a dialog that holds whether the list is open. */
async function show() {
  const picked: string[] = [];
  const heard: string[] = [];
  let openIt = () => {};
  function Held() {
    const [value, setValue] = useState('cove');
    const [open, setOpen] = useState(false);
    const [dialog, setDialog] = useState(true);
    openIt = () => setOpen(true);
    return (
      <Dialog open={dialog} onOpenChange={setDialog}>
        <DialogContent aria-describedby={undefined} onKeyDown={({ key }) => heard.push(key)}>
          <DialogTitle>Start</DialogTitle>
          <PickerField
            id="place"
            label="Place"
            hotkey="P"
            open={open}
            onOpenChange={setOpen}
            shown={{ name: value, detail: 'by the sea', tag: 'last used' }}
            value={value}
            placeholder="Search places"
            recent={['pier', 'gone']}
            groups={[
              { heading: 'Water', items: [item('cove'), item('reef')] },
              { heading: 'Land', items: [item('pier'), { ...item('dune'), disabled: true }] },
            ]}
            onPick={(next) => {
              picked.push(next);
              setValue(next);
            }}
          />
        </DialogContent>
      </Dialog>
    );
  }
  await renderWithMesa(<Held />, fakeBridge().bridge);
  return { picked, heard, open: () => openIt() };
}
const trigger = () => document.getElementById('place') ?? undefined;
const input = () => document.querySelector<HTMLInputElement>('[cmdk-input]');
const rows = () => [...document.querySelectorAll<HTMLElement>('[cmdk-item]')];
const texts = () => rows().map((row) => row.textContent);
const active = () => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent;

test('the row says its label, value, tag and hotkey, and opens on the search', async () => {
  await show();
  expect(trigger()?.textContent).toBe('Placecoveby the sealast usedP');
  expect(trigger()?.getAttribute('aria-label')).toBe('Place: cove by the sea (last used)');
  expect(trigger()?.getAttribute('aria-keyshortcuts')).toBe('P');
  await click(trigger());
  expect(document.activeElement).toBe(input());
  expect([...document.querySelectorAll('[cmdk-group-heading]')].map((h) => h.textContent)).toEqual([
    'Recent',
    'Water',
    'Land',
  ]);
  expect(texts()).toEqual(['pierLand', 'cove', 'reef', 'pier', 'dune']);
  expect(rows().map((row) => row.getAttribute('aria-checked'))).toEqual([
    'false',
    'true',
    'false',
    'false',
    'false',
  ]);
});

test('the arrows move from the current one, Enter picks, and the parent hears no key', async () => {
  const { picked, heard } = await show();
  await click(trigger());
  expect(active()).toBe('cove');
  await press(input(), 'ArrowDown');
  expect(active()).toBe('reef');
  await press(input(), 'Enter');
  expect(picked).toEqual(['reef']);
  expect(rows()).toEqual([]);
  expect(trigger()?.textContent).toContain('reef');
  expect(heard).toEqual([]);
});

test('a search leaves Recent out, says when nothing matches, and picks no disabled one', async () => {
  const { picked } = await show();
  await click(trigger());
  await fill(input(), 'IE');
  expect(texts()).toEqual(['pier']);
  await fill(input(), 'zz');
  expect(texts()).toEqual([]);
  expect(document.querySelector('[cmdk-empty]')?.textContent).toBe('Nothing matches.');
  await fill(input(), 'dune');
  await click(rows()[0]);
  await press(input(), 'Enter');
  expect(picked).toEqual([]);
});

test('Esc closes the list, then the dialog', async () => {
  await show();
  await click(trigger());
  await press(input(), 'Escape');
  expect(rows()).toEqual([]);
  expect(trigger()).toBeDefined();
  await press(trigger(), 'Escape');
  expect(trigger()).toBeUndefined();
});
