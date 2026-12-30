// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { attached, click, envelope, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';

test('the last HTTP result follows the request back to its folder without saving the response', async () => {
  const request = {
    id: 'a',
    name: 'List ships',
    folder: 'Fleet',
    method: 'GET',
    url: 'https://example.invalid/ships',
    description: '',
    body: '',
    headers: [],
    settings: {
      httpVersion: 'Auto',
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 10,
      timeoutMs: 30000,
    },
  };
  const collection = {
    id: 'c',
    name: 'Harbor',
    requests: [request],
    variables: [],
    description: '',
  };
  const workspace = { id: 'w', name: 'Local', collections: [collection], environments: [] };
  let sent: unknown;
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api send': (_, input) => {
      sent = JSON.parse(input ?? '{}');
      return envelope({ status: 422, elapsedMs: 32, bytes: 2, headers: [], body: '{}' });
    },
  });
  await renderWithMesa(<ApiStudioScreen projects={[]} onSession={() => {}} />, bridge);
  await attached();
  expect(document.querySelector('[data-api-studio] h1 + [data-slot="badge"]')?.textContent).toBe(
    'Beta',
  );
  const row = () =>
    document.querySelector<HTMLElement>('[data-group="Fleet"] li button') ?? undefined;
  expect(row()?.textContent).toContain('/ships');
  const folder = () => document.querySelector<HTMLButtonElement>('[data-group="Fleet"] h3 button');
  const search = document.querySelector<HTMLInputElement>('[aria-label="Filter requests"]');
  await click(folder() ?? undefined);
  expect(row()).toBeUndefined();
  await fill(search, 'no matches');
  expect(folder()).toBeNull();
  await fill(search, 'ships');
  expect(row()?.textContent).toContain('/ships');
  await fill(search, '');
  expect(folder()?.getAttribute('aria-expanded')).toBe('false');
  await click(folder() ?? undefined);
  await click(row());
  const fields = document.querySelectorAll('input, textarea');
  expect(document.querySelector('[aria-label="Request URL"]')).toBeTruthy();
  for (const field of fields) {
    expect(field.getAttribute('autocapitalize')).toBe('off');
    expect(field.getAttribute('autocorrect')).toBe('off');
  }
  await click(document.querySelector<HTMLElement>('button[type="submit"]') ?? undefined);
  expect(sent).toEqual({ request, variables: [], attempt: expect.any(String) });
  expect(document.querySelector('[aria-label="Response"]')?.textContent).toContain('422');
  await click(
    [...document.querySelectorAll('aside button')].find((b) => b.textContent === 'Harbor') as
      | HTMLButtonElement
      | undefined,
  );
  expect(row()?.textContent).toContain('422');
  expect(row()?.textContent).toContain('32 ms');
  expect(calls.some((a) => a.includes('save'))).toBe(false);
});
