// @vitest-environment happy-dom
import type { SlashCommand } from '@mesa/core';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import { deferred, envelope, fakeBridge, fill, press, renderWithMesa } from '@/lib/testing';
import { ChatComposer } from '../chat/composer/ChatComposer';
import { SlashMenu } from './SlashMenu';
import { completion, slashGroups, slashQuery } from './slashMatches';
import { useSlashMenu } from './useSlashMenu';

const commands: SlashCommand[] = [
  { name: 'usage', description: 'Show plan usage', source: 'builtin' },
  { name: 'model', description: 'Choose the model', argumentHint: '[model]', source: 'builtin' },
  { name: 'ship', description: 'Ship it', source: 'project' },
  { name: 'lint', description: 'Lint things', source: 'skill' },
];

test('the menu opens only for a slash first with no space, and filters by name and description', () => {
  expect(slashQuery('/us')).toBe('us');
  expect(slashQuery('hi /us')).toBeUndefined();
  expect(slashQuery('/model gpt')).toBeUndefined();
  expect(slashGroups(commands, '').map((g) => g.label)).toEqual(['Built-in', 'Commands', 'Skills']);
  expect(slashGroups(commands, 'us').flatMap((g) => g.items.map((c) => c.name))).toEqual(['usage']);
  expect(slashGroups(commands, 'choose')[0]?.items[0]?.name).toBe('model');
  expect(
    slashGroups(
      [{ name: 'zeta', description: 'uses it', source: 'builtin' }, ...commands],
      'us',
    )[0]?.items.map((c) => c.name),
  ).toEqual(['usage', 'zeta']);
  // The name typed in full is first, so Enter picks it, not a longer name it begins.
  expect(
    slashGroups(
      [{ name: 'usage-credits', description: 'Credits', source: 'builtin' }, ...commands],
      'usage',
    )[0]?.items.map((c) => c.name),
  ).toEqual(['usage', 'usage-credits']);
  expect(completion(commands[1] as SlashCommand)).toBe('/model ');
  expect(completion(commands[0] as SlashCommand)).toBe('/usage');
  expect(completion({ name: '$notes', description: '', source: 'skill' })).toBe('$notes');
});

function Harness(props: { start: string; session?: string }) {
  const [text, setText] = useState(props.start);
  const slash = useSlashMenu(props.session ?? 'aaaaaaaa', text, setText);
  return (
    <div>
      <textarea
        data-testid="box"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={slash.onKeyDown}
      />
      {slash.groups.length > 0 && (
        <SlashMenu groups={slash.groups} active={slash.active} onPick={slash.pick} />
      )}
    </div>
  );
}

const key = (k: string) =>
  document
    .querySelector('[data-testid="box"]')
    ?.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
const flush = () => new Promise((r) => setTimeout(r, 0));
const box = () => document.querySelector<HTMLTextAreaElement>('[data-testid="box"]');
const names = () =>
  [...document.querySelectorAll('[cmdk-item] .font-mono')].map((n) => n.textContent);

test('typing /us offers /usage; arrows move, Tab completes, Esc closes', async () => {
  const { bridge, calls } = fakeBridge({ commands: () => envelope(commands) });
  await renderWithMesa(<Harness start="/" />, bridge);
  await flush();
  expect(calls.some((c) => c.includes('commands'))).toBe(true);
  expect(names()).toEqual(['/usage', '/model', '/ship', '/lint']);
  key('ArrowDown');
  await flush();
  expect(document.querySelector('[cmdk-item][data-selected="true"]')?.textContent).toContain(
    '/model',
  );
  key('Tab');
  await flush();
  expect(box()?.value).toBe('/model ');
  expect(document.querySelector('[cmdk-root]')).toBeNull();
});

test('the active agent owns completions across a late reply, a refresh and a removal', async () => {
  const old = deferred();
  const refresh = deferred();
  const { bridge, calls } = fakeBridge({
    commands: (args) => {
      if (args.at(-1) === 'aaaaaaaa') return old.promise;
      return current;
    },
  });
  let current: unknown = envelope([
    { name: 'bay:map', argumentHint: '[port]', source: 'plugin', description: 'Find a berth' },
    { name: 'deck', source: 'builtin', description: 'Show deck', terminalOnly: true },
  ]);
  function Switch() {
    const [session, select] = useState('aaaaaaaa');
    return (
      <>
        <button type="button" onClick={() => select('bbbbbbbb')}>
          Switch
        </button>
        <Harness start="/" session={session} />
      </>
    );
  }
  await renderWithMesa(<Switch />, bridge);
  await act(async () => document.querySelector('button')?.click());
  await act(async () => old.resolve(envelope(commands)));
  expect(names()).toEqual(['/bay:map', '/deck']);
  expect(box()?.value).toBe('/');
  await fill(box(), '/deck');
  expect(document.body.textContent).toContain('Terminal');
  await press(box(), 'Tab');
  expect(box()?.value).toBe('/deck');
  await fill(box(), '/berth');
  expect(document.body.textContent).toContain('[port]');
  await press(box(), 'Tab');
  expect(box()?.value).toBe('/bay:map ');
  current = refresh.promise;
  await fill(box(), '/');
  expect(names()).toEqual([]);
  await act(async () =>
    refresh.resolve(envelope([{ name: '$light', description: 'Mark', source: 'skill' }])),
  );
  expect(names()).toEqual(['$light']);
  await press(box(), 'Tab');
  expect(box()?.value).toBe('$light');
  expect(names()).toEqual([]);
  current = envelope(commands);
  await fill(box(), '/');
  await press(box(), 'Escape');
  current = envelope([{ name: 'berth', source: 'builtin', description: '' }]);
  await fill(box(), '/be');
  expect(names()).toEqual(['/berth']);
  await fill(box(), '/');
  expect(names()).toEqual(['/berth']);
  await fill(box(), '');
  current = envelope([
    { name: 'dock', source: 'builtin', description: '', terminalOnly: true },
    { name: '$dock-check', source: 'skill', description: '' },
  ]);
  await fill(box(), '/do');
  await press(box(), 'Tab');
  expect(box()?.value).toBe('$dock-check');
  expect(calls.some((args) => args.includes('send'))).toBe(false);
});

test('the active agent never receives a partial Terminal-only match from the composer', async () => {
  const pending = deferred();
  const { bridge } = fakeBridge({ commands: () => pending.promise });
  const send = vi.fn();
  const stop = { working: true, stopping: false, onStop: vi.fn() };
  await renderWithMesa(
    <ChatComposer sessionId="cccccccc" acting={false} onSend={send} stop={stop} />,
    bridge,
  );
  const field = document.querySelector('textarea');
  await fill(field, '/de');
  await press(field, 'Tab');
  await press(field, 'Enter');
  await press(field, 'Escape');
  expect(stop.onStop).not.toHaveBeenCalled();
  expect(send).not.toHaveBeenCalled();
  await fill(field, '/dec');
  await act(async () =>
    pending.resolve(
      envelope([{ name: 'deck', source: 'builtin', description: '', terminalOnly: true }]),
    ),
  );
  expect(field?.form?.querySelector('button[type="submit"]')?.hasAttribute('disabled')).toBe(true);
  await act(async () => field?.form?.requestSubmit());
  expect(names()).toEqual(['/deck']);
  await press(field, 'Tab');
  await press(field, 'Enter');
  expect(send).not.toHaveBeenCalled();
  expect(field?.value).toBe('/dec');
  await press(field, 'Escape');
  expect(names()).toEqual([]);
});
