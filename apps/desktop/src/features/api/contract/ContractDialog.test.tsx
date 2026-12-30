// @vitest-environment happy-dom
import type { ApiContractInput, ApiContractReview } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';

test('contract drift reviews local changes, rejects stale exports and adds only a new draft', async () => {
  const review: ApiContractReview = {
    base: 'abc123',
    target: null,
    snapshot: 'revision-one',
    files: 2,
    changed: true,
    operations: ['POST /ships'],
    added: ['POST /ships'],
    breaking: ['Removed DELETE /ships'],
    lint: ['POST /ships has no operation ID.'],
    comparison: { missing: ['POST /ships'], unmatched: 0 },
    docs: '# API reference\n\n## POST /ships',
    sdk: 'export const requests = {}',
    exported: null,
    draft: null,
  };
  const collection = {
    id: 'c',
    name: 'Fleet',
    description: '',
    requests: [],
    variables: [{ key: 'port', value: 'private-canary', description: '', enabled: true }],
  };
  const inputs: ApiContractInput[] = [];
  const { bridge, calls } = fakeBridge({
    'api list': () =>
      envelope({
        revision: 1,
        workspaces: [
          {
            id: 'w',
            name: 'Local',
            collections: [
              {
                ...collection,
                requests: [
                  // A protocol client can share the HTTP operation's method and path.
                  {
                    id: 'rpc',
                    name: 'List ships',
                    folder: '',
                    method: 'POST',
                    url: 'http://127.0.0.1/ships',
                    client: { kind: 'gRPC', schema: '', method: 'Ships/List' },
                  },
                ],
              },
            ],
            environments: [],
          },
        ],
      }),
    'api contract': (_, raw) => {
      const input: ApiContractInput = JSON.parse(raw ?? '');
      inputs.push(input);
      if (input.action === 'export') {
        if (input.snapshot === 'revision-one')
          return failure('Contract changed. Review again.', 'conflict');
        return envelope({ ...review, exported: '/profile/reference.md' });
      }
      if (input.action === 'draft')
        return envelope({
          ...review,
          draft: { ...collection, id: 'draft', name: 'Contract requests', variables: [] },
        });
      if (input.action === 'append')
        return envelope({
          ...review,
          draft: {
            ...collection,
            requests: [
              {
                id: 'post',
                method: 'POST',
                name: 'New ship',
                url: '{{baseUrl}}/ships',
                folder: '',
              },
            ],
          },
        });
      return envelope(review);
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
  );
  await attached();
  await click(button('Contract'));
  expect(button('Review changes')?.disabled).toBe(true);
  await fill('contract-repository', '/repo');
  await fill('contract-base', 'main');
  await click(button('Review changes'));
  expect(inputs[0]).toEqual({
    repository: '/repo',
    base: 'main',
    spec: 'openapi.yaml',
    collection: [],
    action: 'review',
  });
  expect(document.body.textContent).toContain('Removed DELETE /ships');
  expect(document.body.textContent).toContain('no operation ID');
  await click(button('Documentation'));
  expect(document.querySelector('article')?.textContent).toContain('POST /ships');
  expect(document.querySelector('article')?.textContent).not.toContain('DELETE');
  const search = document.querySelector<HTMLInputElement>('[aria-label="Search documentation"]');
  await fill(search, 'missing');
  expect(document.body.textContent).toContain('No matching operations');
  await fill(search, 'ships');
  expect(document.querySelector('article')?.textContent).toContain('POST /ships');
  await click(button('Export Markdown'));
  expect(inputs[1]?.snapshot).toBe('revision-one');
  expect(document.body.textContent).toContain('Contract changed. Review again.');
  expect(button('Export Markdown')).toBeUndefined();
  review.snapshot = 'revision-two';
  await click(button('Review changes'));
  await click(button('Documentation'));
  await click(button('Export Markdown'));
  expect(document.body.textContent).toContain('Saved in this profile');
  await click(button('Requests (1)'));
  await click(button('Add as new collection'));
  expect(inputs.at(-1)).toMatchObject({ action: 'draft', snapshot: 'revision-two' });
  expect(document.body.textContent).toContain('Contract requests');
  expect(document.body.textContent).toContain('Fleet');
  await click(button('Contract'));
  await fill('contract-repository', '/repo');
  await click(button('Review changes'));
  await click(button('Add missing requests as drafts'));
  expect(inputs.at(-1)).toMatchObject({
    action: 'append',
    selected: ['POST /ships'],
    snapshot: 'revision-two',
  });
  expect(document.body.textContent).toContain('New ship');
  expect(document.body.textContent).toContain('Contract requests');
  expect(calls.some((args) => args.includes('send') || args.includes('save'))).toBe(false);
});
