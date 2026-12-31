import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from '@/app/App';
import { type Hosts, Places } from '@/app/Places';
import type { Platform } from '@/lib/bridge/platform';
import type { Bridge } from '@/lib/client';
import { fakeMachines, fakePlatform } from '@/lib/testing';
import '@/style.css';

// The real App; only the bridge (HTTP to the worktree's CLI) and the OS platform are swapped.
// A machine's commands run through this Mac's `mesa --machine <name>`.
const bridge = (machine?: string): Bridge => async (own, stdin) => {
  const args = machine ? ['--machine', machine, ...own] : own;
  const res = await fetch('/__mesa', { method: 'POST', body: JSON.stringify({ args, stdin }) });
  const envelope = await res.json();
  if (!envelope.ok && envelope.error?.code === 'bridge') throw new Error(envelope.error.message);
  return envelope;
};

// The Rust follow (follow.rs) as a streamed request to the harness's `/__follow`.
const follows = new Map<string, { abort: AbortController; listeners: Set<(line: string) => void> }>();
let nextFollow = 0;
function start(query: string) {
  const id = `f${++nextFollow}-${Date.now()}`;
  const entry = { abort: new AbortController(), listeners: new Set<(line: string) => void>() };
  follows.set(id, entry);
  void fetch(`/__follow?${query}&key=${id}`, {
    signal: entry.abort.signal,
  })
    .then(async (res) => {
      const reader = res.body?.pipeThrough(new TextDecoderStream()).getReader();
      let rest = '';
      for (;;) {
        const { value, done } = (await reader?.read()) ?? { done: true };
        if (done) break;
        const lines = (rest + value).split('\n');
        rest = lines.pop() ?? '';
        for (const line of lines) if (line.trim()) for (const l of entry.listeners) l(line);
      }
    })
    .catch(() => undefined);
  return id;
}
const follow: Platform['follow'] = {
  open: async (sessionId, count) => start(`session=${sessionId}&count=${count}`),
  api: async (command) => start(`api=${command}`),
  onLine: async (id, listener) => {
    follows.get(id)?.listeners.add(listener);
    return () => follows.get(id)?.listeners.delete(listener);
  },
  onExit: async () => () => {},
  ready: async () => {},
  write: async (id, line) => {
    const res = await fetch(`/__follow_write?key=${id}`, { method: 'POST', body: line });
    if (!res.ok) throw new Error("the chat's follow is not running");
  },
  close: async (id) => {
    follows.get(id)?.abort.abort();
    follows.delete(id);
  },
};

const connected = { state: 'connected', version: null } as const;
const hosts: Hosts = {
  bridge,
  platform: () => ({ ...fakePlatform({ machines: fakeMachines(connected).host }), follow }),
};

const root = document.getElementById('root');
if (!root) throw new Error('missing #root');
createRoot(root).render(
  <StrictMode>
    <Places hosts={hosts}>
      <App />
    </Places>
  </StrictMode>,
);
