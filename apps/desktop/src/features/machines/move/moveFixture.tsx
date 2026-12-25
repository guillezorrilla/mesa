import type { MachineMove, MachineMovePlan, MachineSetup } from '@mesa/core';
import { useState } from 'react';
import { vi } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { MachineDialog, type MachineView } from '../dialog/MachineDialog';

const agent = (id: 'claude' | 'antigravity', title: string, state: 'done' | 'todo') => ({
  id,
  title,
  state,
  line: '',
  commands: [],
  canSkip: true,
  needed: state !== 'done',
  asks: false,
});
export const done = (id: 'mesa' | 'tools' | 'stay') => ({ ...agent('claude', id, 'done'), id });
export const setup: MachineSetup = {
  name: 'tide',
  terminal: 'ssh -t tide-pool',
  left: 1,
  steps: [
    done('mesa'),
    done('tools'),
    done('stay'),
    agent('claude', 'Claude Code', 'done'),
    agent('antigravity', 'Antigravity', 'todo'),
  ],
};
export const unit = (kind: string, id: string, title = id) => ({
  key: `${kind}:${id}`,
  kind,
  id,
  title,
});
export const plan: MachineMovePlan = {
  machine: 'tide',
  profile: 'default',
  projects: ['reef'],
  without: [],
  vault: { state: 'goes' },
  goes: [
    { ...unit('project', 'reef'), bytes: 10, there: false, to: '/home/otter/src/reef' },
    { ...unit('session', 'aa000001', 'Lantern'), bytes: 10, there: false },
  ],
  asks: [{ ...unit('file', 'reef/.env'), why: 'it looks like a file with keys' }],
  stays: [],
  running: [unit('session', 'bb000001', 'Still trimming')],
  clashes: [{ ...unit('project', 'cove'), why: 'there is a project cove there already' }],
  careful: [{ key: 'session:aa000001', title: 'Lantern', why: 'a GitHub token is in its chat' }],
  connect: ['Codex'],
  notes: [],
  bytes: 2_000_000,
  free: 5_000_000_000,
  fits: true,
  move: null,
};
const KINDS = ['vault', 'session', 'project', 'settings', 'compare'] as const;
/** The steps of a move whose first `done` ended. */
export const stepsAt = (done: number): MachineMove['steps'] =>
  KINDS.map((step, index) => ({
    step,
    state: index < done ? 'done' : index === done ? 'now' : 'todo',
  }));
export const moved = (over: Partial<MachineMove> = {}): MachineMove => ({
  id: 'm1',
  to: 'tide',
  at: '2026-01-01T10:00:00.000Z',
  projects: ['reef'],
  state: 'copied',
  take: [],
  without: [],
  connect: ['Codex'],
  used: false,
  steps: stepsAt(5),
  progress: null,
  ...over,
});

/** The window of the machine `tide`, whose `mesa` says what `answers` give. */
export async function open(
  answers: Parameters<typeof fakeBridge>[0],
  first: MachineView = { view: 'work', name: 'tide' },
) {
  const mac = fakeBridge({
    'machines setup': () => envelope(setup),
    'machines list': () => envelope({ machines: [], version: '0.0.1' }),
    'machines moves': () => envelope([]),
    'machines code': () =>
      envelope({
        machine: 'tide',
        terminal: 'ssh -t tide-pool',
        hosts: [],
        identity: { name: 'Ada', email: 'ada@example.com' },
        identityHere: { name: null, email: null },
        waits: [],
      }),
    projects: () =>
      envelope([
        { name: 'reef', path: '/src/reef' },
        { name: 'cove', path: '/src/cove' },
      ]),
    ...answers,
  });
  const show = vi.fn();
  const place = { ...THIS_MAC, mac: createClient(mac.bridge), show };
  function Opened() {
    const [view, setView] = useState(first);
    return (
      <PlaceContext value={place}>
        <MachineDialog view={view} onView={setView} onClose={() => {}} />
      </PlaceContext>
    );
  }
  const byTestId = await renderWithMesa(<Opened />, mac.bridge);
  const text = () => byTestId('machine-dialog')[0]?.textContent ?? '';
  const sent = (word: string) => mac.calls.filter((call) => call.includes(word));
  return { mac, text, show, sent };
}
