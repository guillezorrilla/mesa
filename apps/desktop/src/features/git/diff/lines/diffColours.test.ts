// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { loadMonaco } from '@/features/files/editor/monaco/loadMonaco';
import { diffColours } from './diffColours';

test('a long file is coloured in slices, a comment staying one from its start to its end', async () => {
  const text = [
    '/* tide',
    ...Array.from({ length: 6000 }, () => 'const depth = 1;'),
    '*/',
    'const a = 1;',
  ];
  const rows = text.map((right, i) => ({
    kind: 'change' as const,
    left: '',
    right,
    newLine: i + 1,
  }));
  const monaco = await loadMonaco();
  let turns = 0;
  const counting = setInterval(() => turns++);
  const { old, new: lines } = await diffColours(monaco, 'src/tide.ts', rows);
  clearInterval(counting);
  expect(turns).toBeGreaterThan(0);
  expect(old.size).toBe(0);
  expect(lines.size).toBe(text.length);
  const comment = lines.get(1)?.[0]?.color;
  expect(lines.get(5000)).toEqual([expect.objectContaining({ from: 0, color: comment })]);
  expect(lines.get(text.length)?.[0]?.color).not.toBe(comment);
  // Loading Monaco is most of it.
}, 30_000);
