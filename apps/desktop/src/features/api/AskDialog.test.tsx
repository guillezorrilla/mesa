// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  PROJECTS,
  radio,
  renderWithMesa,
} from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';

test('Ask retries a removed source worktree on the same project only when main is selected', async () => {
  const onSession = vi.fn();
  const source = {
    project: 'lantern-cove',
    checkout: '/work/gone',
    session: 'reef',
    file: 'openapi.yaml',
  };
  const request = {
    id: 'r',
    name: 'Ships',
    folder: '',
    method: 'GET',
    url: 'https://example.invalid/api/private?key=secret',
    headers: [],
    body: '',
    description: '',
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
    name: 'Fleet',
    description: '',
    variables: [],
    source,
    requests: [request],
  };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [],
    view: { current: 'r' },
  };
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    open: (args) =>
      args.includes('--checkout=/work/gone')
        ? failure('Worktree removed')
        : envelope({ id: 'new' }),
  });
  await renderWithMesa(<ApiStudioScreen projects={PROJECTS} onSession={onSession} />, bridge);
  await click(button('Ask AI'));
  const preview = document.getElementById('api-ask-preview')?.textContent;
  expect(preview).toBe('GET /api/:segment');
  await click(button('Start session'));
  expect(document.body.textContent).toContain('Worktree removed');
  expect(onSession).not.toHaveBeenCalled();
  await click(radio('Main checkout'));
  await click(button('Start session'));
  const opens = calls.filter((args) => args[1] === 'open');
  expect(opens).toHaveLength(2);
  expect(opens[0]).toContain('--checkout=/work/gone');
  expect(opens[1]).toEqual(opens[0]?.filter((arg) => !arg.startsWith('--checkout=')));
  expect(opens[1]?.at(-1)).toBe('lantern-cove');
  expect(opens[1]?.find((arg) => arg.startsWith('--goal='))).toMatch(/\n\nGET \/api\/:segment$/);
  expect(onSession).toHaveBeenCalledWith('new');
  await click(button('Ask AI'));
  expect(radio('Source checkout')?.getAttribute('aria-checked')).toBe('true');
});
