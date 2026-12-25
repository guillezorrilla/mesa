import type { PrDetail } from '@mesa/core';
import { PrScreen } from '@/features/prs/pullRequest/PrScreen';
import { fakeBridge } from './fakeBridge';
import { PR_ROWS } from './prs';
import { renderWithMesa } from './renderWithMesa';
import { envelope } from './replies';

/** The pull request screen on what `pr()` is at each read, over `more` faked commands. */
export async function showPr(
  pr: () => PrDetail,
  more: Parameters<typeof fakeBridge>[0] = {},
  props: Partial<Parameters<typeof PrScreen>[0]> = {},
) {
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(pr()),
    'prs diff': () => envelope({ rows: PR_ROWS }),
    ...more,
  });
  const byTestId = await renderWithMesa(
    <PrScreen project="storefront" number={477} onBack={() => undefined} {...props} />,
    bridge,
  );
  /** What each `mesa prs <command>` was given. */
  const asked = (command: string) =>
    calls.filter((c) => c[1] === 'prs' && c[2] === command).map((c) => c.slice(3));
  return { byTestId, asked };
}

export const box = (name: string) =>
  document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${name}"]`);
/** A thread, a finding, a draft or an answer, by its label. */
export const card = (name: string) =>
  document.querySelector<HTMLElement>(`article[aria-label="${name}"]`);
/** The button with those words inside `element`. */
export const inside = (element: Element | null | undefined, words: string) =>
  [...(element?.querySelectorAll<HTMLElement>('button') ?? [])].find(
    (each) => each.textContent?.trim() === words,
  );
