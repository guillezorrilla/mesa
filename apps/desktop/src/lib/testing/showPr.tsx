import type { DiffRow, PrDetail, PrSince } from '@mesa/core';
import { act, type ReactNode } from 'react';
import { PrScreen } from '@/features/prs/pullRequest/PrScreen';
import { click, press } from './dom';
import { fakeBridge } from './fakeBridge';
import { PR_ROWS } from './prs';
import { renderWithMesa } from './renderWithMesa';
import { envelope } from './replies';

/** The pull request screen on what `pr()` is at each read, over `more` faked commands. */
export async function showPr(
  pr: () => PrDetail,
  more: Parameters<typeof fakeBridge>[0] = {},
  props: Partial<Parameters<typeof PrScreen>[0]> = {},
  within = (screen: ReactNode) => screen,
) {
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(pr()),
    'prs diff': () => envelope({ rows: PR_ROWS }),
    ...more,
  });
  const byTestId = await renderWithMesa(
    within(<PrScreen project="storefront" number={477} onBack={() => undefined} {...props} />),
    bridge,
  );
  /** What each `mesa prs <command>` was given, without the looks at what is kept. */
  const asked = (command: string) =>
    calls
      .filter((c) => c[1] === 'prs' && c[2] === command && c[3] !== '--kept')
      .map((c) => c.slice(3));
  return { byTestId, asked, calls };
}

/** Answers `prs diff` with `rows` for what came since my review, and with every change when asked. */
export const sinceDiff =
  (rows: DiffRow[], since: Partial<PrSince> = {}) =>
  (args: string[]) =>
    args.includes('--since-review')
      ? envelope({ rows, since: { commit: 'a1', gone: false, commits: 1, ...since } })
      : envelope({ rows: PR_ROWS });

/** A frame, for what waits for the diff or a column to be there. */
export const frame = () =>
  act(async () => void (await new Promise((done) => setTimeout(done, 40))));
/** Presses a screen's key, and lets it land. */
export const pressKey = async (key: string, on: Element = document.body) => {
  await press(on, key);
  await frame();
};

const changesMenu = () =>
  document.querySelector<HTMLElement>('[data-testid="which-changes"]') ?? undefined;
/** What the button of the changes says, the ones the diff has and how many files; none with no choice. */
export const which = () => changesMenu()?.textContent;
/** Opens the menu of the changes; its choices. */
export async function changesChoices() {
  await click(changesMenu());
  return [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];
}
/** Has the diff show the changes of that name. */
export const showChanges = async (name: 'All changes' | 'New since your review') =>
  click((await changesChoices()).find((choice) => choice.textContent?.startsWith(name)));

/** The line over the diff. */
export const status = () => document.querySelector('[data-testid="pr-status"]')?.textContent ?? '';
/** The column of the comments and details. */
export const side = () => document.querySelector('[role="tabpanel"]')?.textContent ?? '';
/** A file's diff. */
export const section = (path: string) =>
  document.querySelector<HTMLElement>(`section[aria-label="${path}"]`);
/** The threads drawn in the diff, each with whether it is open and the one last gone to. */
export const cards = () =>
  [...document.querySelectorAll<HTMLElement>('article')].map((each) => [
    each.getAttribute('aria-label'),
    each.querySelector('[aria-expanded]')?.getAttribute('aria-expanded') === 'true',
    each.hasAttribute('aria-current'),
  ]);
/** The rows of the files column. */
export const files = () =>
  [...document.querySelectorAll<HTMLElement>('[aria-label="Changed files"] button')].map(
    (row) => row.textContent,
  );
export const search = () =>
  document.querySelector<HTMLInputElement>('input[aria-label="Search files"]');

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

/** The button of the row in the column that says `text`, which is named by the row's words. */
export const commentRow = (text: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="tabpanel"] li button[aria-labelledby]')].find(
    (row) =>
      document
        .getElementById(row.getAttribute('aria-labelledby') ?? '')
        ?.textContent?.includes(text),
  );
