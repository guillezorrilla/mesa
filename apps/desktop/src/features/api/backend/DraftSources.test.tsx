// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { button, click, fakeBridge, fakePlatform, labelled, renderWithMesa } from '@/lib/testing';
import { DraftSources } from './DraftSources';

test('backend sync shows and copies the recorded file revision without a Git lookup', async () => {
  const revision = '0123456789abcdef'.repeat(4);
  const sources = [
    { path: 'openapi.json', revision, deleted: false },
    { path: 'routes.ts', deleted: true },
  ];
  const { bridge, calls } = fakeBridge({});
  const platform = fakePlatform();
  await renderWithMesa(<DraftSources session="aaaaaaaa" sources={sources} />, bridge, platform);

  expect(labelled('Show revision for routes.ts')).toBeUndefined();
  await click(labelled('Show revision for openapi.json'));
  const details = document.querySelector('[role="dialog"]');
  expect(details?.textContent).toContain('openapi.json');
  expect(details?.textContent).toContain('SHA-256');
  expect(details?.textContent).toContain(revision);
  await click(button('Copy'));
  expect(platform.pasteboard).toEqual([revision]);
  expect(calls).toEqual([]);
});
