// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { FilterField } from '@/components/controls/FilterField';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { Command, CommandInput } from './command';
import { Input } from './input';
import { Textarea } from './textarea';

test('no text field corrects or capitalizes, and each keeps the line under a misspelled word as it was', async () => {
  await renderWithMesa(
    <>
      <Input />
      <Textarea />
      <FilterField label="Filter" placeholder="Filter" value="" onChange={() => undefined} />
      <Command>
        <CommandInput />
      </Command>
    </>,
    fakeBridge({}).bridge,
  );
  const fields = [...document.querySelectorAll('input, textarea')];
  expect(
    fields.map((each) =>
      ['autocorrect', 'autocapitalize', 'spellcheck'].map((name) => each.getAttribute(name)),
    ),
  ).toEqual([
    ['off', 'off', null],
    ['off', 'off', null],
    ['off', 'off', null],
    // cmdk's own choice.
    ['off', 'off', 'false'],
  ]);
});
