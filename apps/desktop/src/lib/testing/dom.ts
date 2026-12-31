import { act } from 'react';

/** The toasts showing, each as its tone and its text. */
export const toasts = (byTestId: (id: string) => HTMLElement[]) =>
  byTestId('toast').map((t) => [t.dataset.tone, t.querySelector('pre')?.textContent]);
/** The toasts' texts. */
export const toastTexts = (byTestId: (id: string) => HTMLElement[]) =>
  byTestId('toast').map((t) => t.querySelector('pre')?.textContent);

/** Types `value` into `input` as a person does: the input event React's onChange reads. */
const typeInto = (input: HTMLInputElement | HTMLTextAreaElement, value: string) =>
  act(async () => {
    const field =
      input instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(field, 'value')?.set?.call(input, value);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });

/** Types `value` into `input` (or a textarea), or the one with that id. */
export const fill = (
  input: string | HTMLInputElement | HTMLTextAreaElement | null | undefined,
  value: string,
) =>
  typeInto(
    (typeof input === 'string' ? document.getElementById(input) : input) as
      | HTMLInputElement
      | HTMLTextAreaElement,
    value,
  );

/** Types `text` into the command palette's query, found by test id: cmdk owns the input's id. */
export const searchFor = (text: string) => {
  const input = document.querySelector<HTMLInputElement>('[data-testid="palette-query"]');
  if (!input) throw new Error('the command palette is not open');
  return typeInto(input, text);
};

/** Presses `key` on `element`, with any modifiers: one keydown that bubbles. */
export const press = (
  element: Element | null | undefined,
  key: string,
  keys: KeyboardEventInit = {},
) =>
  act(async () => {
    element?.dispatchEvent(
      new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...keys }),
    );
  });

/** Gives `element` a layout width of `px`, which the test DOM never lays out: a resize's room. */
export const layoutWidth = (element: Element | null | undefined, px: number) => {
  if (element) Object.defineProperty(element, 'clientWidth', { value: px, configurable: true });
};

/** Dispatches a primary-button pointer event of `type` on `target`, at `at`. */
export const pointer = (
  target: EventTarget,
  type: string,
  at: { clientX?: number; clientY?: number } = {},
) =>
  act(async () => {
    target.dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        button: 0,
        isPrimary: true,
        pointerType: 'mouse',
        ...at,
      }),
    );
  });

export const click = (element: HTMLElement | undefined) =>
  act(async () => {
    element?.dispatchEvent(
      new PointerEvent('pointerdown', { bubbles: true, button: 0, pointerType: 'mouse' }),
    );
    element?.click();
  });

/** The items of the menu that is open. */
export const menuItems = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];

/** Lets a closing menu or dialog give focus back, which it does a tick later. */
export const focusBack = () => act(() => new Promise<void>((done) => setTimeout(done)));

/** Opens `place` (vault, map, daily, doctor, shortcuts) from the sidebar's More menu. */
export async function openMore(place: string) {
  await click(
    document.querySelector<HTMLElement>('[data-testid="workspace-sidebar"] [aria-label="More"]') ??
      undefined,
  );
  const item = document.querySelector<HTMLElement>(`[role="menuitem"][data-testid="nav-${place}"]`);
  if (!item) throw new Error(`no ${place} in the More menu`);
  await click(item);
  // A person's next click comes after that.
  await focusBack();
}

/** Opens the Grid from Search. */
export async function openGrid() {
  await click(document.querySelector<HTMLElement>('[data-testid="search-trigger"]') ?? undefined);
  await click(
    [...document.querySelectorAll<HTMLElement>('[data-testid="palette-hit"]')].find((hit) =>
      hit.textContent?.includes('Open Grid View'),
    ),
  );
}

/** Go to Sessions, by its shortcut. */
export const goToSessions = () =>
  act(async () => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', metaKey: true, bubbles: true }));
  });

/** Opens the selected session's Session actions, and picks `label` when one is given. */
export async function sessionAction(label?: string) {
  const trigger = document.querySelector<HTMLElement>('[aria-label="Session actions"]');
  if (trigger?.getAttribute('aria-expanded') !== 'true') await click(trigger ?? undefined);
  if (!label) return;
  const item = menuItems().find((each) => each.textContent?.trim() === label);
  if (!item) throw new Error(`no session action ${label}`);
  await click(item);
}

/** Picks `value` in a select as a person does: the change event React's onChange reads. */
export const choose = (select: HTMLElement | undefined, value: string) =>
  act(async () => {
    (select as HTMLSelectElement).value = value;
    select?.dispatchEvent(new Event('change', { bubbles: true }));
  });

/** Picks `name` in the list a PickerField's `trigger` opens. */
export async function pick(trigger: HTMLElement | null | undefined, name: string) {
  await click(trigger ?? undefined);
  const row = [...document.querySelectorAll<HTMLElement>('[cmdk-item]')].find((each) =>
    each.textContent?.startsWith(name),
  );
  if (!row) throw new Error(`no ${name} to pick`);
  await click(row);
}

export const cells = (row: HTMLElement | undefined) =>
  [...(row?.querySelectorAll('td') ?? [])].map((td) => td.textContent);

/** Lets a terminal attach: the fake pty's open and ready settle. */
export const attached = () => act(async () => new Promise((done) => setTimeout(done, 20)));

/** A button by its words, in `page`. */
export const button = (words: string, page = document) =>
  [...page.querySelectorAll('button')].find((each) => each.textContent?.trim() === words);

/** A segmented control's option by its words. */
export const radio = (words: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
    (own) => own.textContent === words,
  );

/** The type menu of API Studio's Authorization, whose `value` is the type. */
export const authType = () =>
  document.querySelector<HTMLButtonElement>('[data-auth-type]') ?? undefined;

/** Opens that menu and lists the types it offers. */
export async function authTypes() {
  await click(authType());
  return [
    ...document.querySelectorAll<HTMLButtonElement>('[aria-label="Choose authorization"] button'),
  ];
}

export async function chooseAuth(type: string) {
  const row = (await authTypes()).find((each) => each.value === type);
  if (!row) throw new Error(`no authorization ${type}`);
  await click(row);
}

/** A tab by how its words start. */
export const tab = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find((each) =>
    each.textContent?.startsWith(name),
  );

/** The first element with that aria-label. */
export const labelled = (label: string, page = document) =>
  page.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
