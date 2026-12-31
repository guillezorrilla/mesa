// @vitest-environment happy-dom
import type { ApiContractInput, ApiContractReview } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';

test('contract drift reviews local edits, rejects stale exports and keeps workspace changes as drafts', async () => {
  const operations = ['POST /ships', 'POST /Ships', 'POST /ships/{id}', 'POST /ships/search'];
  const review: ApiContractReview = {
    base: 'abc123',
    target: null,
    snapshot: 'revision-one',
    files: 2,
    changed: true,
    operations,
    added: ['POST /ships'],
    breaking: ['Removed DELETE /ships'],
    lint: ['POST /ships has no operation ID.'],
    comparison: { missing: ['POST /ships'], unmatched: 0 },
    html: '<h1>Fleet API reference</h1>',
    docs: `# Fleet API reference${operations.map((route) => `\n\n## \`${route}\`\n`).join('')}`,
    cli: '#!/usr/bin/env node\nGET /ships example.invalid',
    templates: { 'POST /ships': '{{baseUrl}}/ships' },
    sources: { 'POST /ships': 'routes.json' },
    sdk: 'export function createClient() {}',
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
      if (input.action === 'changeMethod') return envelope({ written: 'routes.json' });
      if (input.action === 'createRequest') return envelope({ written: 'Fleet/ship.request.yaml' });
      if (input.action === 'exportHtml')
        return envelope({ ...review, exported: '/profile/reference.html' });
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
  await click(button('API specs'));
  expect(button('Review changes')?.disabled).toBe(true);
  await click(button('Import a specification'));
  expect(document.querySelector('[data-testid="api-import"]')).not.toBeNull();
  expect(document.querySelector('[data-testid="api-contract"]')).toBeNull();
  await click(button('Cancel'));
  await click(button('API specs'));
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
  expect(document.body.textContent).toContain('Last file saved in this profile');
  expect(document.querySelector('article')?.textContent).toContain('Fleet API reference');
  await click(button('Export HTML'));
  expect(inputs.at(-1)).toMatchObject({ action: 'exportHtml', snapshot: 'revision-two' });
  expect(document.body.textContent).toContain('/profile/reference.html');
  await click(button('Command line'));
  expect(document.querySelector('[aria-label="Command line for Node"]')?.textContent).toContain(
    'example.invalid',
  );
  await click(button('Change source'));
  await fill('contract-native', 'Fleet');
  await click(button('Review changes'));
  expect(inputs.at(-1)?.collection).toBeUndefined();
  expect(button('Add missing requests as drafts')).toBeUndefined();
  await choose(document.getElementById('contract-operation') ?? undefined, 'POST /ships');
  await choose(document.getElementById('contract-method') ?? undefined, 'GET');
  await click(button('Cancel edit'));
  expect(document.activeElement).toBe(document.getElementById('contract-operation'));
  expect(inputs.some((input) => input.action === 'changeMethod')).toBe(false);
  await choose(document.getElementById('contract-operation') ?? undefined, 'POST /ships');
  expect(document.body.textContent).toContain('{{baseUrl}}/ships');
  await click(button('Create v3 request'));
  expect(inputs.at(-1)).toMatchObject({
    action: 'createRequest',
    native: 'Fleet',
    operation: 'POST /ships',
    snapshot: 'revision-two',
  });
  expect(document.body.textContent).toContain('Saved Fleet/ship.request.yaml');
  await fill('contract-native', '');
  await click(button('Review changes'));
  await choose(document.getElementById('contract-operation') ?? undefined, 'POST /ships');
  await choose(document.getElementById('contract-method') ?? undefined, 'PATCH');
  await click(button('Save method'));
  expect(inputs.at(-1)).toMatchObject({
    action: 'changeMethod',
    operation: 'POST /ships',
    method: 'PATCH',
    snapshot: 'revision-two',
  });
  expect(document.body.textContent).toContain('Saved routes.json');
  await click(button('Review changes'));
  await click(button('Requests 4'));
  await click(document.querySelector<HTMLElement>('[title="Show documentation"]') ?? undefined);
  expect(document.activeElement).toBe(
    document.querySelector('[aria-label="Search documentation"]'),
  );
  const headings = () => [...document.querySelectorAll('article h2')].map((el) => el.textContent);
  expect(headings()).toEqual(['POST /ships']);
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Search documentation"]'),
    'POST /SHIPS',
  );
  expect(headings()).toEqual(operations);
  await click(button('Requests 4'));
  await click(button('Add as new collection'));
  expect(inputs.at(-1)).toMatchObject({ action: 'draft', snapshot: 'revision-two' });
  expect(document.body.textContent).toContain('Contract requests');
  expect(document.body.textContent).toContain('Fleet');
  await click(button('API specs'));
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
