// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  labelled,
  renderWithMesa,
} from '@/lib/testing';
import { initialSettings } from '../editor/settings';
import { RequestShareActions } from './RequestShareActions';

test('request link reviews, cancels, rejects stale drafts and copies only after confirmation, then revokes', async () => {
  const request = {
    id: 'a',
    name: 'Local',
    method: 'POST',
    url: 'https://private.invalid/fleet',
    folder: '',
    description: '',
    body: 'private body',
    headers: [],
    settings: initialSettings,
  };
  let change: () => void = () => {};
  function Editor() {
    const [draft, setDraft] = useState(request);
    change = () => setDraft({ ...request, method: 'PUT' });
    return <RequestShareActions request={draft} project="fleet" />;
  }

  const link = 'https://example.invalid/#fixture';
  const platform = fakePlatform();
  let blocked = true;
  const { bridge, calls } = fakeBridge({
    'share request': (args, stdin) => {
      if (blocked) return failure('Sharing disabled');
      if (args.includes('--yes')) {
        return envelope({ id: 'sealed', link, expiresAt: '2099-01-01T00:00:00Z' });
      }
      const { method } = JSON.parse(stdin ?? '{}');
      const route = args.includes('--paths');
      return envelope({
        template: {
          item: [{ request: { method, url: route ? '{{baseUrl}}/fleet' : '{{baseUrl}}' } }],
        },
        reads: 'Anyone with the link can read it',
        store: 'example.invalid',
        days: 7,
        expect: route ? `${method}-paths` : method,
      });
    },
    'share link': () => envelope({ url: link }),
    'share remove': () => envelope({ id: 'sealed' }),
  });
  const byId = await renderWithMesa(<Editor />, bridge, platform);
  const dialog = () => byId('request-link')[0]?.textContent;
  const publishes = () => calls.filter((args) => args.includes('--yes'));
  await click(button('Share'));
  expect(dialog()).toContain('Sharing disabled');
  blocked = false;
  await click(button('Try again'));
  expect(dialog()).toContain('Anyone with the link');
  expect(dialog()).toContain('{{baseUrl}}');
  expect(dialog()).not.toContain('private.invalid');
  expect(dialog()).not.toContain('private body');
  expect(labelled('Include route')?.getAttribute('aria-checked')).toBe('false');
  blocked = true;
  await click(labelled('Include route'));
  expect(dialog()).toContain('Sharing disabled');
  expect(button('Publish link')).toBeUndefined();
  blocked = false;
  await click(button('Try again'));
  expect(dialog()).not.toContain('/fleet');
  await click(labelled('Include route'));
  expect(dialog()).toContain('/fleet');
  await click(button('Cancel'));
  await click(labelled('Copy link'));
  expect(dialog()).not.toContain('/fleet');
  await click(labelled('Include route'));
  await act(async () => change());
  await click(button('Review changes'));
  expect(dialog()).toContain('PUT');
  expect(dialog()).not.toContain('/fleet');
  await click(labelled('Include route'));
  expect(dialog()).toContain('/fleet');
  expect(calls).toContainEqual(['--json', 'share', 'request', '--paths', '--project=fleet']);
  expect(publishes()).toHaveLength(0);
  expect(platform.pasteboard).toEqual([]);
  await click(button('Publish and copy link'));
  expect(publishes()).toEqual([
    ['--json', 'share', 'request', '--paths', '--project=fleet', '--yes', '--expect=PUT-paths'],
  ]);
  expect(platform.pasteboard).toEqual([link]);
  await click(button('Done'));
  await click(labelled('Copy link'));
  expect(publishes()).toHaveLength(1);
  expect(platform.pasteboard).toEqual([link, link]);
  await click(button('Revoke link'));
  expect(calls.some((args) => args.includes('remove'))).toBe(false);
  await click(button('Revoke link'));
  expect(calls).toContainEqual(['--json', 'share', 'remove', '--', 'sealed']);
  expect(dialog()).toBeUndefined();
});
