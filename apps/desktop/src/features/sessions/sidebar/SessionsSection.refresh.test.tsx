// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import {
  click,
  envelope,
  fakeBridge,
  fakePlatform,
  fakeSessionEvents,
  managedRow,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { useToggleSet } from '@/lib/useToggleSet';
import { useSessions } from '../useSessions';
import { SessionsSection } from './SessionsSection';
import { sidebarGroups, sidebarOrder } from './sidebarGroups';

const coordinator = (progress: string) =>
  managedRow('coord001', {
    name: 'Coordinate the harbor',
    progress: { text: progress, at: '2026-09-25T12:00:00.000Z' },
  });
const worker = (id: string, name: string) =>
  managedRow(id, { name, parent: 'coord001', parentNow: 'coord001' });

/** The sidebar's sessions over the app's own look (useSessions), as the sidebar reads it. */
function Sidebar(props: { names?: boolean }) {
  const [foldedCrew, toggleCrew] = useToggleSet();
  const { data } = useSessions(props.names);
  const groups = sidebarGroups(PROJECTS, data ?? []);
  return (
    <SessionsSection
      groups={groups}
      sessions={data ?? []}
      onProjectsChanged={() => {}}
      onProjectUnregistered={() => {}}
      onBoard={[]}
      order={sidebarOrder(groups, [])}
      view={{ kind: 'session', id: 'coord001' }}
      onView={() => {}}
      closedProjects={[]}
      onToggleProject={() => {}}
      compactSessions={[]}
      onToggleCompact={() => {}}
      foldedCrew={foldedCrew}
      onToggleCrew={toggleCrew}
      chosen={[]}
      onSelection={() => {}}
    />
  );
}

test('folded workers keep a live count and expand to the latest rows', async () => {
  const parent = coordinator('Reading the charts');
  const lost = { ...worker('lost0001', 'lost'), alive: false };
  let rows = [parent, worker('charts01', 'charts'), lost];
  const { bridge } = fakeBridge({
    sessions: (args) => (args.includes('--archived') ? envelope([]) : envelope(rows)),
  });
  const events = fakeSessionEvents();
  const byTestId = await renderWithMesa(
    <Sidebar />,
    bridge,
    fakePlatform({ sessions: events.host }),
  );
  const toggle = () => byTestId('sidebar-crew')[0];
  expect(toggle()?.getAttribute('aria-expanded')).toBe('true');
  await click(toggle());
  expect(byTestId('sidebar-worker')).toHaveLength(0);
  expect(toggle()?.textContent).toContain('1 working');

  // A second top-level card moves the first into a sortable list.
  rows = [...rows, worker('tides001', 'tides'), managedRow('sibling1')];
  await act(async () => events.push());
  expect(toggle()?.getAttribute('aria-expanded')).toBe('false');
  expect(toggle()?.textContent).toContain('3');
  expect(toggle()?.textContent).toContain('2 working');
  await click(toggle());
  expect(byTestId('sidebar-worker')).toHaveLength(3);
});

test("a coordinator's card shows a worker started and a progress line set after it rendered, at the next look", async () => {
  let rows: TreeRow[] = [coordinator('Reading the charts'), worker('charts01', 'charts')];
  const { bridge } = fakeBridge({
    sessions: (args) => (args.includes('--archived') ? envelope([]) : envelope(rows)),
  });
  const events = fakeSessionEvents();
  const byTestId = await renderWithMesa(
    <Sidebar />,
    bridge,
    fakePlatform({ sessions: events.host }),
  );
  expect(byTestId('sidebar-worker').map((row) => row.dataset.sessionId)).toEqual(['charts01']);
  rows = [
    coordinator('Starting the tides'),
    worker('charts01', 'charts'),
    worker('tides001', 'tides'),
  ];
  await act(async () => events.push());
  expect(byTestId('sidebar-worker').map((row) => row.dataset.sessionId)).toEqual([
    'charts01',
    'tides001',
  ]);
  expect(byTestId('session-progress').map((line) => line.textContent)).toEqual([
    'Starting the tides',
  ]);
});

test("a coordinator's card shows a worker started and a progress line set after it rendered, even past a look that never answers", async () => {
  vi.useFakeTimers();
  try {
    let rows: TreeRow[] = [coordinator('Reading the charts'), worker('charts01', 'charts')];
    let stuck = false;
    const { bridge } = fakeBridge({
      sessions: (args) =>
        args.includes('--archived') ? envelope([]) : stuck ? new Promise(() => {}) : envelope(rows),
    });
    const events = fakeSessionEvents();
    const byTestId = await renderWithMesa(
      <Sidebar />,
      bridge,
      fakePlatform({ sessions: events.host }),
    );
    const workers = () => byTestId('sidebar-worker').map((row) => row.dataset.sessionId);
    const progress = () => byTestId('session-progress').map((line) => line.textContent);
    expect(workers()).toEqual(['charts01']);
    expect(progress()).toEqual(['Reading the charts']);
    // One look never answers; the next hook event asks for another behind it.
    stuck = true;
    await act(async () => events.push());
    stuck = false;
    rows = [
      coordinator('Starting the tides'),
      worker('charts01', 'charts'),
      worker('tides001', 'tides'),
    ];
    await act(async () => events.push());
    expect(workers()).toEqual(['charts01']);
    // Given up at the limit, so the look behind it shows the new worker and progress line.
    await act(async () => vi.advanceTimersByTime(30_000));
    expect(workers()).toEqual(['charts01', 'tides001']);
    expect(progress()).toEqual(['Starting the tides']);
  } finally {
    vi.useRealTimers();
  }
});

test('a session no one has named is named at a look, and none is once naming is off', async () => {
  const { bridge, calls } = fakeBridge({
    sessions: () => envelope([managedRow('coord001', { goal: 'Chart the harbor' })]),
  });
  const named = () => calls.filter((args) => args.includes('--auto')).length;
  await renderWithMesa(<Sidebar />, bridge, fakePlatform());
  expect(named()).toBe(0);
  await renderWithMesa(<Sidebar names />, bridge, fakePlatform());
  expect(named()).toBe(1);
});
