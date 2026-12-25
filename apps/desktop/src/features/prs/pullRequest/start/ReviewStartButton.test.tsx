// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { ReviewStartButton } from './ReviewStartButton';

/** The button of a GitHub PR, and what it started. */
async function shown(props: Partial<Parameters<typeof ReviewStartButton>[0]>) {
  document.body.innerHTML = '';
  const starts: [string, boolean][] = [];
  const byTestId = await renderWithMesa(
    <ReviewStartButton
      round="first"
      usual="drafts"
      host="GitHub"
      onStart={(mode, always) => starts.push([mode, always])}
      onOpen={() => {}}
      {...props}
    />,
    fakeBridge().bridge,
  );
  return { byTestId, starts, face: byTestId('start-review')[0] as HTMLButtonElement };
}

test('its face says the usual way and starts it', async () => {
  const faces = [
    ['first', 'drafts', 'Start review'],
    ['first', 'post', 'Review and post'],
    ['next', 'drafts', 'Re-review'],
    ['next', 'post', 'Re-review and post'],
  ] as const;
  for (const [round, usual, text] of faces) {
    const { face, starts } = await shown({ round, usual });
    expect(face.textContent).toBe(text);
    await click(face);
    expect(starts).toEqual([[usual, false]]);
  }
});

test('its face waits until the usual way is read', async () => {
  const { face } = await shown({ usual: undefined });
  expect(face.disabled).toBe(true);
});

test('its menu marks the usual way, and the tick goes with the pick', async () => {
  const { byTestId, starts } = await shown({ usual: 'post' });
  await click(byTestId('review-mode')[0]);
  expect(byTestId('review-mode-drafts')[0]?.textContent).not.toContain('usual here');
  expect(byTestId('review-mode-post')[0]?.textContent).toContain('usual here');
  await click(byTestId('review-mode-always')[0]);
  expect(byTestId('review-mode-always')[0]?.getAttribute('aria-checked')).toBe('true');
  await click(byTestId('review-mode-drafts')[0]);
  expect(starts).toEqual([['drafts', true]]);

  // The next time it opens, the tick is off.
  await click(byTestId('review-mode')[0]);
  expect(byTestId('review-mode-always')[0]?.getAttribute('aria-checked')).toBe('false');
});
