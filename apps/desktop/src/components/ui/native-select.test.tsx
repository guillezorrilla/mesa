// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { NativeSelect, NativeSelectOptGroup, NativeSelectOption } from './native-select';

const items = () => [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];

test('a click opens the menu on the options, and a pick changes the select and its form', async () => {
  const changed = vi.fn();
  await renderWithMesa(
    <form onChange={(event) => changed(new FormData(event.currentTarget).get('lamp'))}>
      <NativeSelect name="lamp" aria-label="Lamp" defaultValue="red">
        <NativeSelectOption value="red">Red</NativeSelectOption>
        <NativeSelectOptGroup label="Harbor">
          <NativeSelectOption value="green">Green</NativeSelectOption>
          <NativeSelectOption value="gone" disabled>
            Gone
          </NativeSelectOption>
        </NativeSelectOptGroup>
      </NativeSelect>
    </form>,
    fakeBridge({}).bridge,
  );
  const select = document.querySelector('select') as HTMLSelectElement;
  const press = new MouseEvent('mousedown', { bubbles: true, cancelable: true, button: 0 });
  await act(async () => void select.dispatchEvent(press));
  expect(press.defaultPrevented).toBe(true);
  expect(items().map((item) => item.textContent)).toEqual(['Red', 'Green', 'Gone']);
  expect(items().map((item) => item.getAttribute('aria-checked'))).toEqual([
    'true',
    'false',
    'false',
  ]);
  expect(items()[2]?.hasAttribute('data-disabled')).toBe(true);
  expect(document.querySelector('[role="menu"]')?.textContent).toContain('Harbor');
  await click(items()[1]);
  expect(select.value).toBe('green');
  expect(changed).toHaveBeenCalledExactlyOnceWith('green');
  expect(items()).toEqual([]);
});
