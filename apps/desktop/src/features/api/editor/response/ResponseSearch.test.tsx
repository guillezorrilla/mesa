// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { click, fakeBridge, fill, press, renderWithMesa } from '@/lib/testing';
import { ResponseSearch } from './ResponseSearch';

test('dense response search wraps across every literal match with bounded highlights', async () => {
  const body = `${'k.'.repeat(2 ** 21 - 3)}kxK.`;
  await renderWithMesa(
    <ResponseSearch body={body} json={false} find search={() => {}} />,
    fakeBridge().bridge,
  );
  const field = document.querySelector<HTMLInputElement>('[aria-label="Find in response"]');
  const status = () => document.querySelector('search [role="status"]')?.textContent;
  const current = () => document.querySelector('mark[aria-current="true"]')?.textContent;
  await fill(field, 'K.');
  expect(status()).toBe('1 of 2097150');
  await press(field, 'Enter', { shiftKey: true });
  expect(status()).toBe('2097150 of 2097150');
  expect(current()).toBe('K.');
  expect(document.querySelectorAll('mark').length).toBeLessThanOrEqual(1001);
  expect(document.querySelector('pre')?.textContent).toBe(body);
  await click(document.querySelector<HTMLElement>('[aria-label="Next match"]') ?? undefined);
  expect(status()).toBe('1 of 2097150');
  expect(current()).toBe('k.');
});
