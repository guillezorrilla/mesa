// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { MarkdownView } from '@/components/text/MarkdownView';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { findRanges } from './findRanges';
import { lineOf, sourceOf } from './sourceOf';

const TEXT = `---
title: Tides
---

# Tide *notes*

The **spring tide** comes with a [new moon](moon.md), twice a month.

- first \`low\`
- second

\`\`\`ts
const low = 1;
const high = 5;
\`\`\`

| Port | Tide |
| --- | --- |
| Lisbon | 06:12 |
`;

const drawn = async () => {
  const byTestId = await renderWithMesa(
    <div data-testid="text">
      <MarkdownView text={TEXT} sourced link={(href, children) => <a href={href}>{children}</a>} />
    </div>,
    fakeBridge().bridge,
  );
  return byTestId('text')[0] as HTMLElement;
};
/** From the first place that reads `start` to the end of the first that reads `end`. */
const select = (root: HTMLElement, start: string, end = start) => {
  const [from] = findRanges(root, start);
  const [to] = findRanges(root, end);
  const range = document.createRange();
  if (!from || !to) throw new Error('not in the text');
  range.setStart(from.startContainer, from.startOffset);
  range.setEnd(to.endContainer, to.endOffset);
  return range;
};

test('a selection gives its own source, with the marks of what it takes whole', async () => {
  const root = await drawn();
  const source = (start: string, end?: string) => sourceOf(select(root, start, end), TEXT);
  expect(source('comes with')).toBe('comes with');
  expect(source('spring tide')).toBe('**spring tide**');
  expect(source('ring ti')).toBe('ring ti');
  expect(source('tide comes', 'moon')).toBe('**spring tide** comes with a [new moon](moon.md)');
  expect(source('Tide notes')).toBe('# Tide *notes*');
  expect(source('Tide notes', 'The spring')).toBe('# Tide *notes*\n\nThe **spring tide**');
  expect(source('first', 'second')).toBe('- first `low`\n- second');
  expect(source('high = 5')).toBe('high = 5');
  expect(source('Lisbon', '06:12')).toBe('| Lisbon | 06:12 |');
  expect(source('second', 'Port')).toBe(TEXT.slice(TEXT.indexOf('- second')).trim());
});

test('what is drawn knows its line in the file, below its front matter', async () => {
  const root = await drawn();
  const line = (words: string) => lineOf(findRanges(root, words)[0]?.startContainer ?? null, TEXT);
  expect(line('Tide notes')).toBe(5);
  expect(line('comes with')).toBe(7);
  expect(line('second')).toBe(10);
  expect(line('Lisbon')).toBe(19);
});

test('find reads across bold words and never across two blocks', async () => {
  const root = await drawn();
  expect(findRanges(root, 'THE SPRING TIDE comes').map(String)).toEqual(['The spring tide comes']);
  expect(findRanges(root, 'month.first')).toEqual([]);
  expect(findRanges(root, 'low')).toHaveLength(2);
});
