// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import {
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  PROJECTS,
  renderWithMesa,
  toastTexts,
} from '../testing';
import { useCommand } from './useCommand';

test('refresh keeps same-command data, and one asked meanwhile runs after it', async () => {
  const first = deferred();
  const second = deferred();
  let requests = 0;
  const { bridge } = fakeBridge({
    projects: () => {
      requests++;
      return requests === 1 ? envelope(PROJECTS) : requests === 2 ? first.promise : second.promise;
    },
  });
  function Projects() {
    const { data, refresh } = useCommand('projects.list');
    return (
      <div>
        <span data-testid="projects">{data?.map((p) => p.name).join(', ')}</span>
        <button type="button" data-testid="refresh" onClick={() => void refresh()}>
          Refresh
        </button>
      </div>
    );
  }
  const byTestId = await renderWithMesa(<Projects />, bridge);
  const names = () => byTestId('projects')[0]?.textContent;
  expect(names()).toBe('lantern-cove, tide');
  await act(async () => byTestId('refresh')[0]?.click());
  expect(names()).toBe('lantern-cove, tide');
  await act(async () => byTestId('refresh')[0]?.click());
  expect(requests).toBe(2);
  await act(async () => first.resolve(envelope(PROJECTS)));
  expect(requests).toBe(3);
  await act(async () => second.resolve(envelope([PROJECTS[0]])));
  expect(names()).toBe('lantern-cove');
});

test('a screen shown again starts from its last reply while it reloads', async () => {
  const reload = deferred();
  let requests = 0;
  const { bridge } = fakeBridge({
    projects: () => (++requests === 1 ? envelope(PROJECTS) : reload.promise),
  });
  function Projects() {
    const { data, busy } = useCommand('projects.list');
    return (
      <span data-testid="projects" data-busy={busy}>
        {data?.map((p) => p.name).join(', ')}
      </span>
    );
  }
  function Toggle() {
    const [shown, setShown] = useState(true);
    return (
      <>
        <button type="button" data-testid="toggle" onClick={() => setShown((v) => !v)}>
          Toggle
        </button>
        {shown && <Projects />}
      </>
    );
  }
  const byTestId = await renderWithMesa(<Toggle />, bridge);
  expect(byTestId('projects')[0]?.textContent).toBe('lantern-cove, tide');
  await act(async () => byTestId('toggle')[0]?.click());
  await act(async () => byTestId('toggle')[0]?.click());
  // Shown again: the last reply at once, reloading behind it.
  expect(requests).toBe(2);
  expect(byTestId('projects')[0]?.textContent).toBe('lantern-cove, tide');
  expect(byTestId('projects')[0]?.dataset.busy).toBe('true');
  await act(async () => reload.resolve(envelope([PROJECTS[0]])));
  expect(byTestId('projects')[0]?.textContent).toBe('lantern-cove');
});

test('a refreshing read alerts a failure once, and again only after it recovers', async () => {
  const broken = () => failure('sessions: cannot read', 'invalid_config');
  const replies = [broken(), broken(), broken(), broken(), envelope(PROJECTS), broken()];
  const { bridge } = fakeBridge({ projects: () => replies.shift() });
  function Projects() {
    const { refresh } = useCommand('projects.list');
    return (
      <button type="button" data-testid="refresh" onClick={() => void refresh()}>
        Refresh
      </button>
    );
  }
  function Screen() {
    const [opened, setOpened] = useState(0);
    return (
      <>
        <Projects key={opened} />
        <button type="button" data-testid="reopen" onClick={() => setOpened(opened + 1)} />
      </>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const refresh = () => click(byTestId('refresh')[0]);
  expect(toastTexts(byTestId)).toEqual(['sessions: cannot read']);
  await click(
    byTestId('toast')[0]?.querySelector<HTMLElement>('[aria-label="Dismiss"]') ?? undefined,
  );
  // The same failure on the next refreshes: the dismissed alert stays closed.
  await refresh();
  await refresh();
  expect(toastTexts(byTestId)).toEqual([]);
  // Nor on a screen opened again.
  await click(byTestId('reopen')[0]);
  expect(toastTexts(byTestId)).toEqual([]);
  // It recovers, then fails again: that is news, so it alerts.
  await refresh();
  await refresh();
  expect(toastTexts(byTestId)).toEqual(['sessions: cannot read']);
});

test('refreshEverywhere in one reader reaches every reader of the same read; a plain refresh stays its own', async () => {
  let names = ['tide'];
  const { bridge } = fakeBridge({
    projects: () => envelope(names.map((name) => ({ ...PROJECTS[0], name }))),
  });
  function Reader(props: { id: string; refreshes?: boolean }) {
    const { data, refresh, refreshEverywhere } = useCommand('projects.list');
    return (
      <div>
        <span data-testid={props.id}>{data?.map((p) => p.name).join(', ')}</span>
        {props.refreshes && (
          <>
            <button type="button" data-testid="refresh" onClick={() => void refresh()}>
              Refresh
            </button>
            <button type="button" data-testid="everywhere" onClick={() => void refreshEverywhere()}>
              Everywhere
            </button>
          </>
        )}
      </div>
    );
  }
  const byTestId = await renderWithMesa(
    <>
      <Reader id="screen" refreshes />
      <Reader id="sidebar" />
    </>,
    bridge,
  );
  expect(byTestId('sidebar')[0]?.textContent).toBe('tide');
  names = ['tide', 'harbour'];
  await click(byTestId('refresh')[0]);
  expect(byTestId('screen')[0]?.textContent).toBe('tide, harbour');
  expect(byTestId('sidebar')[0]?.textContent).toBe('tide');
  await click(byTestId('everywhere')[0]);
  expect(byTestId('sidebar')[0]?.textContent).toBe('tide, harbour');
});

test('a change to a read no longer shown lets the one shown now still land', async () => {
  const other = deferred();
  const { bridge } = fakeBridge({
    'tickets scopes': (args) =>
      args.includes('jira') ? envelope({ trackers: ['jira'] }) : other.promise,
  });
  let late = () => {};
  function Scopes() {
    const [tracker, setTracker] = useState<'jira' | 'linear'>('jira');
    const { data, mutate } = useCommand('tickets.scopes', { tracker });
    return (
      <button
        type="button"
        data-testid="scopes"
        onClick={() => {
          late = () => mutate((last) => last);
          setTracker('linear');
        }}
      >
        {JSON.stringify(data)}
      </button>
    );
  }
  const byTestId = await renderWithMesa(<Scopes />, bridge);
  await click(byTestId('scopes')[0]);
  await act(async () => late());
  await act(async () => other.resolve(envelope({ trackers: ['linear'] })));
  expect(byTestId('scopes')[0]?.textContent).toBe('{"trackers":["linear"]}');
});
