// @vitest-environment happy-dom
import type { DoctorReport, HooksStatus, InboxItem } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { OpenSettingsContext } from '@/features/settings/useOpenSettings';
import {
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { NotificationsMenu } from './NotificationsMenu';

const hooks: InboxItem = {
  id: '2026-09-23T10:00:00.000Z:hooks',
  session: '',
  at: '2026-09-23T10:00:00.000Z',
  kind: 'doctor',
  title: 'Session hooks are not enabled',
  detail: "Mesa can't tell when a coding agent needs you or finishes a turn.",
  fix: 'hooks install',
  read: false,
  target: { kind: 'doctor' },
};
const finished: InboxItem = {
  id: '2026-09-23T09:00:00.000Z:turn',
  session: 'aaaaaaaa',
  at: '2026-09-23T09:00:00.000Z',
  kind: 'finished',
  title: 'Session turn finished',
  read: false,
  target: { kind: 'session', id: 'aaaaaaaa' },
};
const REVIEW =
  'The next Codex start asks you to review hooks: choose "Review hooks" in "Hooks need review" and trust Mesa\'s entries.';
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );

test('an automation notice retains reconnect guidance and opens Automations', async () => {
  const failure: InboxItem = {
    ...hooks,
    kind: 'automation',
    title: 'Automation failed: Refresh tides',
    detail: 'Notion needs reconnecting: run mesa sources connect notion',
    fix: undefined,
    target: { kind: 'automations' },
  };
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope([failure]),
    'notifications read': () => envelope({ id: failure.id, read: true }),
  });
  let opened = 0;
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {
        opened++;
      }}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />,
    bridge,
  );
  expect(byTestId('inbox-panel')[0]?.textContent).toContain(failure.detail);
  await click(button('Review automation'));
  expect(opened).toBe(1);
  expect(calls.some((args) => args[2] === 'read' && args.at(-1) === failure.id)).toBe(true);
});

test('a Doctor notice explains itself and its fix runs, then Doctor rechecks', async () => {
  const { data } = (await fakeBridge().bridge(['--json', 'hooks', 'status'])) as {
    data: HooksStatus;
  };
  let installed = false;
  let rechecks = 0;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope(installed ? [finished] : [hooks, finished]),
    'hooks status': () => envelope({ ...data, installed }),
    'notifications read': (args) =>
      envelope(args.at(-1) === '--all' ? { count: 1 } : { id: args.at(-1), read: true }),
    'hooks install': () => {
      installed = true;
      return envelope({ changed: true, codex: { changed: false, hint: '' }, receipt: null });
    },
  });
  const opened: string[] = [];
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={(id) => opened.push(id)}
      onDoctor={() => opened.push('doctor')}
      onAutomations={() => opened.push('automations')}
      onSettings={() => {}}
      onRecheck={async () => {
        rechecks++;
      }}
    />,
    bridge,
  );
  const panel = () => byTestId('inbox-panel')[0]?.textContent ?? '';
  expect(byTestId('nav-inbox')[0]?.getAttribute('aria-label')).toBe('Notifications, 2 unread');
  expect(panel()).toContain('2 unread');
  expect(panel()).toContain("Session hooks are not enabledMesa can't tell when a coding agent");
  await click(button('Enable hooks'));
  expect(calls.some((args) => args[1] === 'hooks' && args[2] === 'install')).toBe(true);
  expect(rechecks).toBe(1);
  expect(panel()).not.toContain('Session hooks are not enabled');
  await click(button('Mark all read'));
  expect(calls.some((args) => args[2] === 'read' && args.at(-1) === '--all')).toBe(true);
  await click(button('Session turn finished'));
  expect(opened).toEqual(['aaaaaaaa']);
});

test('an install notice previews MCP cleanup and reconciles a CLI fix without writing', async () => {
  const { data } = (await fakeBridge().bridge(['--json', 'hooks', 'status'])) as {
    data: HooksStatus;
  };
  let fixed = false;
  let rechecks = 0;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope(rechecks ? [] : [hooks]),
    'hooks status': () =>
      envelope(
        fixed
          ? data
          : {
              ...data,
              antigravityMounts: { ...data.antigravityMounts, left: true },
              needsUpdate: true,
            },
      ),
  });
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {
        rechecks++;
      }}
    />,
    bridge,
  );
  await click(button('Enable hooks'));
  expect(byTestId('hooks-update-dialog')[0]?.textContent).toContain('old MCP entries');
  await click(button('Not now'));
  fixed = true;
  await click(button('Enable hooks'));
  expect(rechecks).toBe(1);
  expect(button('Enable hooks')).toBeUndefined();
  expect(calls.some((args) => args[1] === 'hooks' && args[2] === 'install')).toBe(false);
});

test('a hook update notice keeps failures actionable and retries a failed recheck without reinstalling', async () => {
  const update: InboxItem = {
    ...hooks,
    title: 'Session hooks need an update',
    detail:
      "Your coding agents run Mesa's older hooks, so sessions can miss its tracking and advice.",
    fix: 'hooks update',
  };
  const { data } = (await fakeBridge().bridge(['--json', 'hooks', 'status'])) as {
    data: HooksStatus;
  };
  let attempts = 0;
  let verificationReads = 0;
  let rechecks = 0;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope([update]),
    'hooks status': () => {
      if (attempts < 2) return envelope({ ...data, stale: true, needsUpdate: true });
      if (++verificationReads === 1) return envelope({ ...data, stale: true, needsUpdate: true });
      if (verificationReads === 2) return failure('Cannot read hooks.json', 'invalid_config');
      return envelope(data);
    },
    'hooks install': () =>
      ++attempts === 1
        ? failure('Fix invalid settings.json', 'invalid_config')
        : envelope({ changed: true, codex: { changed: true, hint: REVIEW }, receipt: null }),
  });
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {
        rechecks++;
      }}
    />,
    bridge,
  );
  expect(button('Enable hooks')).toBeUndefined();
  await click(button('Update hooks'));
  const dialog = () => byTestId('hooks-update-dialog')[0]?.textContent;
  const submit = () => click(byTestId('hooks-update-submit')[0]);
  expect(attempts).toBe(0);
  await submit();
  expect(dialog()).toContain('Fix invalid settings.json');
  expect(dialog()).toContain('Try again');
  await submit();
  expect(dialog()).toContain('still out of date');
  await submit();
  expect(dialog()).toContain('Cannot read hooks.json');
  expect(toastTexts(byTestId)).toEqual([]);
  expect(dialog()).not.toContain('up to date');
  await submit();
  expect(dialog()).toContain('Session hooks are up to date');
  expect(dialog()).toContain(REVIEW);
  expect(calls.filter((args) => args[1] === 'hooks' && args[2] === 'install')).toHaveLength(3);
  expect(rechecks).toBe(3);
});

test('Clear all asks first, then clears the whole center in one call', async () => {
  let cleared = false;
  const closed: boolean[] = [];
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope(cleared ? [] : [hooks, { ...finished, read: true }]),
    'notifications clear --all': () => {
      cleared = true;
      return envelope({ count: 2 });
    },
  });
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={(open) => closed.push(open)}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />,
    bridge,
  );
  const clears = () => calls.filter((args) => args[2] === 'clear');
  await click(button('Clear all'));
  expect(closed).toContain(false);
  expect(byTestId('clear-notifications-dialog')[0]?.textContent).toContain('2 notices, 1 unread');
  expect(clears()).toEqual([]);
  await click(byTestId('confirm-clear-notifications')[0]);
  expect(clears()).toEqual([['--json', 'notifications', 'clear', '--all']]);
  expect(byTestId('clear-notifications-dialog')).toHaveLength(0);
  expect(byTestId('nav-inbox')[0]?.getAttribute('aria-label')).toBe('Notifications');
});

test('notice times read as relative times', () => {
  const now = Date.parse('2026-09-30T12:00:00.000Z');
  expect(timeAgo('2026-09-30T11:59:40.000Z', now)).toBe('just now');
  expect(timeAgo('2026-09-30T11:15:00.000Z', now)).toBe('45m ago');
  expect(timeAgo('2026-09-30T09:00:00.000Z', now)).toBe('3h ago');
  expect(timeAgo('2026-09-23T10:00:00.000Z', now)).toBe(
    new Date('2026-09-23T10:00:00.000Z').toLocaleDateString(),
  );
});

test('a new Doctor report is read into the bell without opening the menu', async () => {
  let recorded = false;
  const { bridge } = fakeBridge({ notifications: () => envelope(recorded ? [hooks] : []) });
  function Harness() {
    const [doctor, setDoctor] = useState<DoctorReport>();
    return (
      <>
        <button
          type="button"
          onClick={() => {
            recorded = true;
            setDoctor({ healthy: true, summary: 'ready', checks: [] });
          }}
        >
          Doctor ran
        </button>
        <NotificationsMenu
          open={false}
          onOpenChange={() => {}}
          onSession={() => {}}
          onDoctor={() => {}}
          onAutomations={() => {}}
          onSettings={() => {}}
          onRecheck={async () => {}}
          doctor={doctor}
        />
      </>
    );
  }
  const byTestId = await renderWithMesa(<Harness />, bridge);
  expect(byTestId('nav-inbox')[0]?.getAttribute('aria-label')).toBe('Notifications');
  await click(button('Doctor ran'));
  expect(byTestId('nav-inbox')[0]?.getAttribute('aria-label')).toBe('Notifications, 1 unread');
});

test('opening a session reads its notice, so the bell counts one fewer unread', async () => {
  const other: InboxItem = {
    ...finished,
    id: '2026-09-23T09:30:00.000Z:other',
    session: 'bbbbbbbb',
    target: { kind: 'session', id: 'bbbbbbbb' },
  };
  const read = new Set<string>();
  const { bridge, calls } = fakeBridge({
    notifications: () =>
      envelope([other, finished].map((item) => ({ ...item, read: read.has(item.id) }))),
    'notifications read': (args) => {
      read.add(String(args.at(-1)));
      return envelope({ id: args.at(-1), read: true });
    },
  });
  function Harness() {
    const [session, setSession] = useState<string>();
    return (
      <>
        <button type="button" onClick={() => setSession('aaaaaaaa')}>
          Open session
        </button>
        <NotificationsMenu
          open={false}
          onOpenChange={() => {}}
          onSession={() => {}}
          onDoctor={() => {}}
          onAutomations={() => {}}
          onSettings={() => {}}
          onRecheck={async () => {}}
          session={session}
        />
      </>
    );
  }
  const byTestId = await renderWithMesa(<Harness />, bridge);
  const bell = () => byTestId('nav-inbox')[0]?.getAttribute('aria-label');
  expect(bell()).toBe('Notifications, 2 unread');
  await click(button('Open session'));
  expect(calls.filter((args) => args[2] === 'read').map((args) => args.at(-1))).toEqual([
    finished.id,
  ]);
  expect(bell()).toBe('Notifications, 1 unread');
});

test('a notice a newer turn replaced is read quietly, without an error toast', async () => {
  const newer: InboxItem = { ...finished, id: '2026-09-23T09:05:00.000Z:turn', read: true };
  let replaced = false;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope([replaced ? newer : finished]),
    // The session finished another turn after the list was read, so its old notice is gone.
    'notifications read': (args) => {
      replaced = true;
      return failure(`no inbox item ${args.at(-1)}`);
    },
  });
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open={false}
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {}}
      session="aaaaaaaa"
    />,
    bridge,
  );
  expect(calls.filter((args) => args[2] === 'read').map((args) => args.at(-1))).toEqual([
    finished.id,
  ]);
  expect(toastTexts(byTestId)).toEqual([]);
  expect(byTestId('nav-inbox')[0]?.getAttribute('aria-label')).toBe('Notifications');
});

const release: InboxItem = {
  id: '2026-09-23T11:00:00.000Z:release:0.1.6',
  session: '',
  at: '2026-09-23T11:00:00.000Z',
  kind: 'release',
  title: "What's new in v0.1.6",
  read: false,
  target: { kind: 'release', version: '0.1.6' },
  notes: {
    version: '0.1.6',
    date: '2026-09-23',
    added: ['Tide charts in the minimap.', 'A <b>bold</b> lantern board.'],
    changed: ['The Board opens faster.'],
    fixed: [
      'Kelp sync.',
      'Reef scroll.',
      'Harbor lights.',
      'Buoy names.',
      'Dock order.',
      'Gull tray.',
    ],
  },
};

test('a release notice sums its notes, expands to them as plain text, and expanding marks it read', async () => {
  let read = false;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope([{ ...release, read }]),
    'notifications read': (args) => {
      read = true;
      return envelope({ id: args.at(-1), read: true });
    },
    'notifications clear': (args) => envelope({ id: args.at(-1), cleared: true }),
  });
  let closed = 0;
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={(open) => {
        if (!open) closed++;
      }}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />,
    bridge,
  );
  expect(byTestId('release-summary')[0]?.textContent).toBe('2 new · 1 changed · 6 fixed');
  expect(byTestId('release-notes')).toHaveLength(0);

  await click(button('Show notes'));
  const notes = byTestId('release-notes')[0];
  expect(
    [...(notes?.querySelectorAll('[data-slot="badge"]') ?? [])].map((b) => b.textContent),
  ).toEqual(['New', 'Changed', 'Fixed']);
  expect(notes?.querySelectorAll('li')).toHaveLength(9);
  // A note is text, never markup.
  expect(notes?.querySelector('b')).toBeNull();
  expect(notes?.textContent).toContain('A <b>bold</b> lantern board.');
  expect(calls.filter((args) => args[2] === 'read').map((args) => args.at(-1))).toEqual([
    release.id,
  ]);
  // It opens in place: the menu stays open.
  expect(closed).toBe(0);

  await click(button('Hide notes'));
  expect(byTestId('release-notes')).toHaveLength(0);
  // Expanding again does not mark it read twice.
  await click(button("What's new in v0.1.6"));
  expect(byTestId('release-notes')).toHaveLength(1);
  expect(calls.filter((args) => args[2] === 'read')).toHaveLength(1);

  await click(button("Clear What's new in v0.1.6"));
  expect(calls.some((args) => args[2] === 'clear' && args.at(-1) === release.id)).toBe(true);
});

test('Mark all read marks every notice, a release notice too, in one call', async () => {
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope([release, finished]),
    'notifications read': () => envelope({ count: 2 }),
  });
  await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />,
    bridge,
  );
  await click(button('Mark all read'));
  expect(calls.filter((args) => args[2] === 'read').map((args) => args.at(-1))).toEqual(['--all']);
});

test('a gate notice shows its question and one button per option; a click resolves it and the notice goes, a refused one says why', async () => {
  const gate: InboxItem = {
    id: '2026-09-23T11:00:00.000Z:gate:g-metres00',
    session: 'aaaaaaaa',
    sessionTitle: 'Tide charts',
    at: '2026-09-23T11:00:00.000Z',
    kind: 'gate',
    title: 'Store tide heights in metres or feet?',
    gate: {
      id: 'g-metres00',
      options: ['metres', 'feet'],
      question: 'Store tide heights in metres or feet?',
    },
    read: false,
    target: { kind: 'session', id: 'aaaaaaaa' },
  };
  let open = true;
  let refuse = false;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope(open ? [gate] : []),
    'gates resolve': () => {
      open = false;
      return refuse
        ? { ok: false, error: { code: 'usage', message: 'gate g-metres00 was resolved' } }
        : envelope({ id: 'g-metres00', option: 'metres' });
    },
  });
  const menu = () => (
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />
  );
  const byTestId = await renderWithMesa(menu(), bridge);
  expect(byTestId('inbox-item')[0]?.textContent).toContain(gate.title);
  expect(button('feet')).toBeDefined();
  await click(button('metres'));
  expect(calls.find((args) => args[1] === 'gates')).toEqual([
    '--json',
    'gates',
    'resolve',
    'g-metres00',
    '--',
    'metres',
  ]);
  expect(byTestId('inbox-item')).toHaveLength(0);
  expect(document.querySelector('[role="alert"]')).toBeNull();

  open = true;
  refuse = true;
  await renderWithMesa(menu(), bridge);
  await click(button('feet'));
  expect(byTestId('inbox-item')).toHaveLength(0);
  expect(document.querySelector('[role="alert"]')?.textContent).toBe(
    'gate g-metres00 was resolved',
  );
});

test('a plan limit notice shows its bar, opens Usage, and says whether sessions continue after the reset', async () => {
  const limit: InboxItem = {
    id: '2026-09-23T11:00:00.000Z:limit',
    session: '',
    at: '2026-09-23T11:00:00.000Z',
    kind: 'limit',
    title: 'Claude Opus weekly limit at 82%, resets Sat 6pm',
    percent: 82,
    read: false,
    target: { kind: 'usage' },
  };
  const { bridge } = fakeBridge({
    notifications: () => envelope([limit]),
    'notifications read': () => envelope({ id: limit.id, read: true }),
  });
  const opened: string[] = [];
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onUsage={() => opened.push('usage')}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />,
    bridge,
  );
  const panel = byTestId('inbox-panel')[0];
  expect(panel?.textContent).toContain('Claude Opus weekly limit at 82%, resets Sat 6pm');
  expect(panel?.textContent).toContain('Continue after reset: off');
  const bar = panel?.querySelector('[aria-label="82% used"]');
  expect(bar?.className).toContain('bg-state-waiting');
  await click(button('Open Usage'));
  expect(opened).toEqual(['usage']);
});

test('a cleanup notice names the branches that went and links to its setting', async () => {
  const cleaned: InboxItem = {
    id: '2026-09-23T11:00:00.000Z:cleanup',
    session: '',
    at: '2026-09-23T11:00:00.000Z',
    kind: 'cleanup',
    title: 'Cleaned 2 worktrees in lantern-cove, freed 2.1 GB',
    detail: 'feat/tide, fix/buoy',
    read: false,
    target: { kind: 'inbox' },
  };
  const { bridge } = fakeBridge({ notifications: () => envelope([cleaned]) });
  const opened: string[] = [];
  const byTestId = await renderWithMesa(
    <OpenSettingsContext value={(category) => opened.push(category)}>
      <NotificationsMenu
        open
        onOpenChange={() => {}}
        onSession={() => {}}
        onDoctor={() => {}}
        onAutomations={() => {}}
        onSettings={() => {}}
        onRecheck={async () => {}}
      />
    </OpenSettingsContext>,
    bridge,
  );
  const panel = byTestId('inbox-panel')[0];
  expect(panel?.textContent).toContain('Cleaned 2 worktrees in lantern-cove, freed 2.1 GB');
  expect(panel?.textContent).toContain('feat/tide, fix/buoy');
  await click(button('Cleanup settings'));
  expect(opened).toEqual(['git']);
});

test('a notice of someone who asked from Slack allows them, and goes', async () => {
  const channel = 'https://lantern-cove.slack.com/archives/C0COVE';
  const stranger: InboxItem = {
    id: '2026-09-23T11:00:00.000Z:slack:Ev0001',
    session: '',
    at: '2026-09-23T11:00:00.000Z',
    kind: 'automation',
    title: 'Pebble (U0PEBBLE) asked from Slack, but may not',
    slack: { channel, allow: 'U0PEBBLE' },
    read: false,
    target: { kind: 'inbox' },
  };
  let allowed = false;
  const { bridge, calls } = fakeBridge({
    notifications: () => envelope(allowed ? [] : [stranger]),
    'slack askers': () => {
      allowed = true;
      return envelope({ asker: { id: 'U0PEBBLE' }, allowed: true, changed: true });
    },
  });
  const byTestId = await renderWithMesa(
    <NotificationsMenu
      open
      onOpenChange={() => {}}
      onSession={() => {}}
      onDoctor={() => {}}
      onAutomations={() => {}}
      onSettings={() => {}}
      onRecheck={async () => {}}
    />,
    bridge,
  );
  const row = byTestId('inbox-item')[0];
  expect(row?.querySelector('a')?.getAttribute('href')).toBe(channel);
  expect(row?.textContent).not.toContain('Review automation');
  await click(button('Allow'));
  expect(calls.find((args) => args[1] === 'slack')).toEqual([
    '--json',
    'slack',
    'askers',
    'add',
    'U0PEBBLE',
  ]);
  expect(byTestId('inbox-item')).toHaveLength(0);
});

test('a gate refused after the menu closed says why when it opens again, until it closes', async () => {
  const gate: InboxItem = {
    ...finished,
    kind: 'gate',
    title: 'Metres or feet?',
    gate: { id: 'g-metres00', options: ['metres', 'feet'], question: 'Metres or feet?' },
  };
  const reply = deferred();
  const { bridge } = fakeBridge({
    notifications: () => envelope([gate]),
    'gates resolve': () => reply.promise,
  });
  function Menu() {
    const [open, setOpen] = useState(true);
    return (
      <>
        <button type="button" onClick={() => setOpen((last) => !last)}>
          Toggle
        </button>
        <NotificationsMenu
          open={open}
          onOpenChange={() => {}}
          onSession={() => {}}
          onDoctor={() => {}}
          onAutomations={() => {}}
          onSettings={() => {}}
          onRecheck={async () => {}}
        />
      </>
    );
  }
  const byTestId = await renderWithMesa(<Menu />, bridge);
  await click(button('metres'));
  await click(button('Toggle'));
  await act(async () => reply.resolve(failure('gate g-metres00 was resolved')));
  await click(button('Toggle'));
  expect(byTestId('inbox-panel')[0]?.textContent).toContain('gate g-metres00 was resolved');
  await click(button('Toggle'));
  await click(button('Toggle'));
  expect(byTestId('inbox-panel')[0]?.textContent).not.toContain('gate g-metres00 was resolved');
});
