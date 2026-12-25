// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { fakeBridge, press, renderWithMesa } from '@/lib/testing';
import { SegmentedControl } from './SegmentedControl';

test('the switch is one radio group, which the arrows move', async () => {
  const picked: string[] = [];
  await renderWithMesa(
    <SegmentedControl
      label="View"
      options={[
        ['list', 'List'],
        ['board', 'Board'],
      ]}
      defaultValue="list"
      onChange={(to) => picked.push(to)}
    />,
    fakeBridge({}).bridge,
  );
  const [list, board] = document.querySelectorAll<HTMLElement>(
    '[role="radiogroup"][aria-label="View"] [role="radio"]',
  );
  expect(list?.getAttribute('aria-checked')).toBe('true');
  list?.focus();
  await press(list, 'ArrowRight');
  await new Promise((done) => setTimeout(done));
  expect(document.activeElement).toBe(board);
  expect(picked).toEqual(['board']);
});
