// @vitest-environment happy-dom
import type { Check, HooksStatus, TmuxWindow } from '@mesa/core';
import { expect, test } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  openMore,
  renderWithMesa,
  report,
} from '@/lib/testing';
import { App } from '../App';

const check = (version: string): Check => ({
  name: 'tmux',
  ok: true,
  status: 'ok',
  version,
  hint: '',
});

test('the Doctor screen shares the header run; Recheck runs doctor again', async () => {
  let version = 1;
  const { bridge, calls } = fakeBridge({
    doctor: () => envelope(report([check(`3.${version++}`)])),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');

  expect(byTestId('doctor-row')[0]?.textContent).toContain('3.1');
  await click(byTestId('doctor-recheck')[0]);
  expect(byTestId('doctor-row')[0]?.textContent).toContain('3.2');
  expect(calls.filter((c) => c[1] === 'doctor')).toHaveLength(2);
  expect(calls.filter((c) => c[1] === 'windows')).toHaveLength(2);
});

test('Doctor shows stale and missing hooks on the collapsed agent rows without reading diagnostics', async () => {
  const { data } = (await fakeBridge().bridge(['--json', 'hooks', 'status'])) as {
    data: HooksStatus;
  };
  const { bridge, calls } = fakeBridge({
    doctor: () => envelope(report(['codex', 'agy'].map((name) => ({ ...check('1.0'), name })))),
    'hooks status': () =>
      envelope({
        ...data,
        needsUpdate: true,
        codex: { ...data.codex, stale: true, installed: false },
        antigravity: { ...data.antigravity, installed: false },
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  const labels = byTestId('agent-capability').map(
    (row) => row.querySelector('button')?.textContent,
  );
  expect(labels[1]).toContain('Hooks need update');
  expect(labels[2]).toContain('Hooks not installed');
  expect(byTestId('doctor-update-hooks')).toHaveLength(1);
  expect(calls.some((args) => args.includes('diagnostics'))).toBe(false);
});

test('an unreadable hooks file keeps individual Doctor warnings visible', async () => {
  const { bridge } = fakeBridge({
    doctor: () =>
      envelope(
        report([
          { name: 'codex hooks Stop', status: 'warn', ok: false, hint: 'Trust the Stop hook' },
        ]),
      ),
    'hooks status': () => failure('Settings could not be read', 'internal'),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('doctor-panel')[0]?.textContent).toContain('Trust the Stop hook');
});

test('Doctor shows installed versions with tested versions in the details', async () => {
  const claude: Check = { name: 'claude', ok: true, status: 'ok', version: '2.1.358', hint: '' };
  const { bridge } = fakeBridge({ doctor: () => envelope(report([check('3.7c'), claude])) });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  const rows = byTestId('agent-capability');
  expect(rows[0]?.querySelector('button')?.textContent).toContain('2.1.358');
  expect(rows[1]?.textContent).toContain('Not installed');
  await click(rows[0]?.querySelector('button') ?? undefined);
  expect(rows[0]?.querySelector('dl')?.textContent).toContain('Tested2.1.358');
});

test('the Doctor screen says rules only when no decision model is in use, with Set up', async () => {
  const decisions: Check = {
    name: 'decisions',
    ok: true,
    status: 'ok',
    version: 'rules',
    hint: 'rules only',
  };
  const { bridge } = fakeBridge({ doctor: () => envelope(report([check('3.6'), decisions])) });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('doctor-row')[1]?.textContent).toContain('rules only');
  await click(
    [...(byTestId('doctor-row')[1]?.querySelectorAll('button') ?? [])].find(
      (b) => b.textContent?.trim() === 'Set up',
    ),
  );
  expect(
    document.querySelector('[aria-label="Settings categories"] [aria-current="page"]')?.textContent,
  ).toBe('Smarter decisions');
});

test('the Doctor screen names the decision model in use', async () => {
  const hint = 'rules first; clef below confidence 0.7';
  const decisions: Check = { name: 'decisions', ok: true, status: 'ok', version: 'clef', hint };
  const { bridge } = fakeBridge({ doctor: () => envelope(report([check('3.6'), decisions])) });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('doctor-row')[1]?.textContent).toContain('clef');
  expect(byTestId('doctor-row')[1]?.textContent).toContain(hint);
});

test('the Doctor screen counts only live sessions under tmux', async () => {
  const window = (name: string, dead: boolean): TmuxWindow => ({
    project: 'lantern-cove',
    window: name,
    index: 0,
    panePid: 4242,
    command: '2.1.282',
    path: '/src/lantern-cove',
    activity: '2026-09-25T12:00:00.000Z',
    dead,
    held: false,
  });
  const { bridge } = fakeBridge({
    doctor: () => envelope(report([check('3.7c')])),
    windows: () => envelope([window('claude-aaaaaa', false), window('claude-bbbbbb', true)]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('doctor-row')[0]?.textContent).toContain('1 session running');
  expect(byTestId('doctor-panel')[0]?.textContent).not.toContain('claude-aaaaaa');
});

test('the Doctor screen shows the Claude hooks and installs them when missing', async () => {
  let installed = false;
  const { bridge, calls } = fakeBridge({
    'hooks status': () =>
      envelope({ path: '/h/.claude/settings.json', installed, stale: false, events: {} }),
    'hooks install': () => {
      installed = true;
      return envelope({
        path: '/h/.claude/settings.json',
        installed,
        stale: false,
        events: {},
        changed: true,
      });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('hooks-install')).toHaveLength(1);
  await click(byTestId('hooks-install')[0]);
  expect(calls).toContainEqual(['--json', 'hooks', 'install']);
  expect(byTestId('hooks-uninstall')).toHaveLength(1);
  expect(byTestId('agent-capability')[0]?.textContent).toContain('/h/.claude/settings.json');
});

test('an unhealthy report shows its summary and each row by status', async () => {
  const missing: Check = {
    name: 'tmux',
    ok: false,
    status: 'fail',
    hint: 'install with `brew install tmux`',
  };
  const verdict = { healthy: false, summary: 'nothing can run without tmux' };
  const { bridge } = fakeBridge({ doctor: () => envelope(report([missing], verdict)) });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('doctor-summary')[0]?.textContent).toBe('nothing can run without tmux');
  expect(byTestId('doctor-row')[0]?.dataset.status).toBe('fail');
});

test('the Doctor panel shows both kinds of hook, each with its fix when missing', async () => {
  const hookRows: Check[] = [
    {
      name: 'claude hooks',
      ok: false,
      status: 'warn',
      hint: 'not installed: run `mesa hooks install`',
    },
    {
      name: 'tmux hooks',
      ok: false,
      status: 'warn',
      hint: 'not set on mesa-default: `mesa sessions` starts the server with it',
    },
  ];
  const { bridge } = fakeBridge({ doctor: () => envelope(report(hookRows)) });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  const rows = byTestId('doctor-row');
  for (const [i, check] of hookRows.entries()) {
    expect(rows[i]?.dataset.status).toBe('warn');
    expect(rows[i]?.textContent).toContain(check.hint);
  }
});

test('installing the hooks from the Doctor panel runs doctor again, so its row agrees', async () => {
  const { bridge, calls } = fakeBridge({
    'hooks status': () =>
      envelope({
        path: '/h/.claude/settings.json',
        installed: false,
        stale: false,
        events: {},
        tmux: { socket: 'mesa-default', server: true, paneDied: true },
      }),
    'hooks install': () =>
      envelope({
        path: '/h/.claude/settings.json',
        installed: true,
        stale: false,
        events: {},
        changed: true,
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  const doctorRuns = () => calls.filter((c) => c[1] === 'doctor').length;
  const before = doctorRuns();
  await click(byTestId('hooks-install')[0]);
  expect(doctorRuns()).toBe(before + 1);
});

test('Doctor shows each Codex trust state and installs when only Claude hooks exist', async () => {
  let installed = false;
  const { bridge, calls } = fakeBridge({
    'hooks status': () =>
      envelope({
        path: '/h/.claude/settings.json',
        installed: true,
        stale: false,
        events: {},
        codex: {
          path: '/h/.codex/hooks.json',
          installed,
          stale: false,
          events: { SessionStart: installed, Stop: installed },
          trusted: { SessionStart: false, Stop: true },
          hint: 'Start Codex and review hooks in Hooks need review.',
        },
      }),
    'hooks install': () => {
      installed = true;
      return envelope({ changed: true });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('codex-hooks-status')[0]?.textContent).toContain('SessionStart: Not installed');
  await click(byTestId('hooks-install')[0]);
  expect(calls).toContainEqual(['--json', 'hooks', 'install']);
  expect(byTestId('codex-hooks-status')[0]?.textContent).toContain('SessionStart: Untrusted');
  expect(byTestId('codex-hooks-status')[0]?.textContent).toContain('Stop: Trusted');
  expect(byTestId('codex-hooks-status')[0]?.textContent).toContain('Hooks need review');
});

test("Doctor's install removes Mesa's old Antigravity MCP entries (ADR-0031)", async () => {
  let left = true;
  const { bridge, calls } = fakeBridge({
    'hooks status': () =>
      envelope({
        path: '/h/.claude/settings.json',
        installed: true,
        stale: false,
        events: {},
        codex: {
          path: '/h/.codex/hooks.json',
          installed: true,
          events: {},
          trusted: {},
          hint: '',
          rulesPath: '/h/.codex/rules/mesa.rules',
          rules: true,
        },
        antigravity: { path: '/h/.gemini/config/hooks.json', installed: true, stale: false },
        antigravityMounts: {
          path: '/h/.gemini/config/mcp_config.json',
          rulePath: '/h/.gemini/antigravity-cli/settings.json',
          left,
        },
      }),
    'hooks install': () => {
      left = false;
      return envelope({ changed: true });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('antigravity-mcp-status')[0]?.textContent).toBe(
    "Antigravity MCP entries: Mesa's old mesa-vault and mesa-decisions entries (install removes them) in /h/.gemini/config/mcp_config.json",
  );
  expect(byTestId('codex-rules-status')[0]?.textContent).toBe(
    "Codex rules for Mesa's commands: Installed in /h/.codex/rules/mesa.rules",
  );
  await click(byTestId('hooks-install')[0]);
  expect(calls).toContainEqual(['--json', 'hooks', 'install']);
  expect(byTestId('antigravity-mcp-status')[0]?.textContent).toContain(
    'None (sessions use the mesa CLI)',
  );
});

test('Doctor shows a malformed Antigravity MCP file as conflicting beside working hooks', async () => {
  const conflict = '/h/.gemini/config/mcp_config.json: not valid JSON; fix it before Mesa edits it';
  const { bridge } = fakeBridge({
    'hooks status': () =>
      envelope({
        path: '/h/.claude/settings.json',
        installed: true,
        stale: false,
        events: {},
        codex: { path: '/h/.codex/hooks.json', installed: true, events: {}, trusted: {}, hint: '' },
        antigravity: { path: '/h/.gemini/config/hooks.json', installed: true, stale: false },
        antigravityMounts: {
          path: '/h/.gemini/config/mcp_config.json',
          rulePath: '/h/.gemini/antigravity-cli/settings.json',
          left: false,
          conflict,
        },
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('agent-capability')[0]?.textContent).toContain('Installed');
  expect(byTestId('antigravity-mcp-status')[0]?.textContent).toContain(
    `Antigravity MCP entries: Conflicting (${conflict})`,
  );
});

test('Doctor installs the missing Antigravity instruction hook', async () => {
  let installed = false;
  const { bridge, calls } = fakeBridge({
    'hooks status': () =>
      envelope({
        path: '/h/.claude/settings.json',
        installed: true,
        stale: false,
        events: {},
        codex: { path: '/h/.codex/hooks.json', installed: true, events: {}, trusted: {}, hint: '' },
        antigravity: {
          path: '/h/.gemini/config/hooks.json',
          installed,
          stale: false,
          events: { PreInvocation: installed },
        },
      }),
    'hooks install': () => {
      installed = true;
      return envelope({ changed: true });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  expect(byTestId('agent-capability')[2]?.textContent).toContain('Hooks not installed');
  await click(byTestId('hooks-install')[0]);
  expect(calls).toContainEqual(['--json', 'hooks', 'install']);
  expect(byTestId('agent-capability')[2]?.textContent).toContain('Installed');
});

test('Install on a missing tmux runs doctor install, then doctor again so the row turns ok', async () => {
  let installed = false;
  const missing: Check = {
    name: 'tmux',
    ok: false,
    status: 'fail',
    hint: 'not found on PATH',
    install: 'brew install tmux',
  };
  const { bridge, calls } = fakeBridge({
    doctor: () => envelope(report([installed ? check('3.7c') : missing])),
    'doctor install': () => {
      installed = true;
      return envelope({ name: 'tmux', installed: true });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  await click(byTestId('install-button')[0]);
  expect(calls).toContainEqual(['--json', 'doctor', 'install', 'tmux']);
  expect(byTestId('doctor-row')[0]?.dataset.status).toBe('ok');
  expect(byTestId('install-button')).toHaveLength(0);
});

test('Stop them on leftover tmux servers runs doctor --fix, then the row turns ok', async () => {
  let stopped = false;
  const leftover: Check = {
    name: 'tmux servers',
    ok: false,
    status: 'warn',
    hint: '1 left by profiles that no longer exist: mesa-gone (running). mesa doctor --fix stops them',
    stoppable: true,
  };
  const { bridge, calls } = fakeBridge({
    doctor: (args) => {
      if (args.includes('--fix')) stopped = true;
      const checks = [stopped ? { ...check('3.7c'), name: 'tmux servers' } : leftover];
      return envelope({ ...report(checks), ...(args.includes('--fix') ? { stopped: [{}] } : {}) });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  await click(byTestId('stop-servers')[0]);
  expect(calls).toContainEqual(['--json', 'doctor', '--fix']);
  expect(byTestId('doctor-panel')[0]?.textContent).not.toContain('Deleted profiles');
  expect(byTestId('stop-servers')).toHaveLength(0);
});

test("Install without Homebrew says so, with brew.sh and Homebrew's installer to copy", async () => {
  const missing: Check = {
    name: 'tmux',
    ok: false,
    status: 'fail',
    hint: 'not found on PATH',
    install: 'brew install tmux',
  };
  const { bridge } = fakeBridge({
    doctor: () => envelope(report([missing])),
    'doctor install': () => failure('Homebrew is not installed; see https://brew.sh', 'not_found'),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openMore('doctor');
  await click(byTestId('install-button')[0]);
  expect(byTestId('install-no-brew')[0]?.textContent).toBe(
    "Homebrew is required.brew.sh Copy Homebrew's installer",
  );
});
