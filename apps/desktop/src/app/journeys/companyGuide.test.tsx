// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { App } from '@/app/App';
import { fakeSetup } from '@/features/company/guide/guideFixture';
import { click, fill, renderWithMesa } from '@/lib/testing';

test('the company guide is alone in the window, and closing it leads back with the answers kept', async () => {
  const byTestId = await renderWithMesa(<App />, fakeSetup().bridge);
  const seen = (id: string) => {
    const [found] = byTestId(id);
    return !!found && !found.closest('[hidden]');
  };
  await click(byTestId('nav-doctor')[0]);
  await click(byTestId('open-settings')[0]);
  const settings = [...document.querySelectorAll<HTMLElement>('[data-testid="settings"] button')];
  await click(settings.find((own) => own.textContent === 'Organization'));
  await click(byTestId('company-guide-open')[0]);
  expect(seen('company-guide')).toBe(true);
  expect(byTestId('settings')).toEqual([]);
  for (const beside of ['app-name', 'nav-doctor', 'open-settings'])
    expect(seen(beside)).toBe(false);
  await fill('company-name', 'Larkfield');
  await click(byTestId('step-next')[0]);
  await click(byTestId('company-close')[0]);
  expect(seen('company-guide')).toBe(false);
  expect(seen('app-name')).toBe(true);
  expect(seen('doctor-panel')).toBe(true);
  expect(byTestId('settings')[0]?.textContent).toContain('Mesa for Larkfield');
  expect(byTestId('company-guide-open')[0]?.textContent).toBe('Continue');
});
