// @vitest-environment happy-dom
import type { HooksStatus } from '@mesa/core';
import { expect, test } from 'vitest';
import { App } from '@/app/App';
import { click, envelope, fakeBridge, openMore, renderWithMesa, report } from '@/lib/testing';

const REVIEW =
  'The next Codex start asks you to review hooks: choose "Review hooks" in "Hooks need review" and trust Mesa\'s entries.';

/**
 * The App on the Sessions view over hooks that `needsUpdate` (until installed), where an install
 * changes Codex's hook commands when `codexChanged`.
 */
async function render(needsUpdate: boolean, codexChanged = false) {
  const healthy = (await fakeBridge().bridge(['--json', 'hooks', 'status'])) as {
    data: HooksStatus;
  };
  const state = { needsUpdate };
  const { bridge, calls } = fakeBridge({
    doctor: () =>
      envelope(
        report(
          ['claude hooks', 'codex hooks UserPromptSubmit', 'codex hooks PostToolUse'].map(
            (name) => ({
              name,
              ok: !state.needsUpdate,
              status: state.needsUpdate ? 'warn' : 'ok',
              hint: state.needsUpdate ? 'needs an update: run `mesa hooks install`' : '',
            }),
          ),
        ),
      ),
    'hooks status': () =>
      envelope(
        state.needsUpdate
          ? {
              ...healthy.data,
              installed: false,
              stale: true,
              needsUpdate: true,
              events: { StopFailure: false, SessionStart: true },
              codex: {
                ...healthy.data.codex,
                installed: false,
                stale: true,
                events: { UserPromptSubmit: false, PostToolUse: false, Stop: true },
              },
            }
          : healthy.data,
      ),
    'hooks install': () => {
      state.needsUpdate = false;
      return envelope({
        changed: true,
        codex: { changed: codexChanged, hint: codexChanged ? REVIEW : '' },
        receipt: null,
      });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  return {
    calls,
    state,
    card: () => byTestId('hooks-update-card')[0],
    byTestId,
    dialog: () => byTestId('hooks-update-dialog')[0],
  };
}

const button = (within: HTMLElement | undefined, label: string) =>
  [...(within?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find(
    (b) => b.textContent === label || b.getAttribute('aria-label') === label,
  );

test('the card and Doctor preview outdated hooks and only confirmation installs and rechecks', async () => {
  const { card, dialog, calls, byTestId } = await render(true);
  const installs = () => calls.filter((args) => args[1] === 'hooks' && args[2] === 'install');
  expect(card()?.textContent).toContain("Mesa's session hooks need an update");
  await click(button(card(), 'Update hooks'));
  await click(button(dialog(), 'Not now'));
  expect(dialog()).toBeUndefined();
  expect(card()).toBeDefined();
  await openMore('doctor');
  await click(byTestId('doctor-update-hooks')[0]);
  expect(dialog()?.textContent).toContain('Claude CodeStopFailure');
  expect(dialog()?.textContent).toContain('CodexUserPromptSubmit, PostToolUse');
  expect(dialog()?.textContent).not.toContain('SessionStart');
  expect(installs()).toHaveLength(0);
  await click(button(dialog(), 'Update hooks'));
  expect(installs()).toEqual([['--json', 'hooks', 'install']]);
  expect(dialog()?.textContent).toContain('Session hooks are up to date');
  expect(dialog()?.textContent).not.toContain('approve');
  await click(button(dialog(), 'Done'));
  expect(byTestId('doctor-row').map((row) => row.dataset.status)).toEqual(['ok', 'ok', 'ok']);
  expect(byTestId('doctor-update-hooks')).toHaveLength(0);
  expect(byTestId('hooks-uninstall')).toHaveLength(1);
});

test('no card for hooks never installed or current ones (needsUpdate false)', async () => {
  const { card } = await render(false);
  expect(card()).toBeUndefined();
});

test('an update from the CLI clears the card and rechecks Doctor without installing', async () => {
  const { card, dialog, calls, state } = await render(true);
  state.needsUpdate = false;
  const before = calls.length;
  await click(button(card(), 'Update hooks'));
  expect(dialog()?.textContent).toContain('Session hooks are up to date');
  await click(button(dialog(), 'Done'));
  expect(card()).toBeUndefined();
  expect(calls.slice(before).some((args) => args[1] === 'doctor')).toBe(true);
  expect(calls.some((args) => args[1] === 'hooks' && args[2] === 'install')).toBe(false);
});

test('closing the card hides it', async () => {
  const { card } = await render(true);
  await click(button(card(), 'Close notice'));
  expect(card()).toBeUndefined();
});

test("an update that changed Codex's hooks says once how to approve them in Codex", async () => {
  const { card, dialog } = await render(true, true);
  await click(button(card(), 'Update hooks'));
  await click(button(dialog(), 'Update hooks'));
  expect(dialog()?.textContent).toContain("Codex needs you to approve Mesa's updated hooks");
  expect(dialog()?.textContent).toContain(REVIEW);
  await click(button(dialog(), 'Done'));
  expect(dialog()).toBeUndefined();
  expect(card()).toBeUndefined();
});
