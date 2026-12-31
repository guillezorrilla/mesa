import type {
  ApiCaptured,
  ApiCaptureSetup,
  ApiMockCall,
  ApiMockCondition,
  ApiMockSetup,
} from '@mesa/core/browser';
import type { ChatFollowHost } from '@/lib/bridge/platform';

type Kinds = {
  mock: { setup: ApiMockSetup; event: ApiMockCall };
  capture: { setup: ApiCaptureSetup; event: ApiCaptured };
};
export type LocalKind = keyof Kinds;
export type LocalView<K extends LocalKind> = {
  state: 'stopped' | 'starting' | 'running' | 'stopping';
  /** What it was last started with, so a screen opened again shows it. */
  setup?: Kinds[K]['setup'];
  url?: string;
  events: Kinds[K]['event'][];
  error: string;
};
type Line<K extends LocalKind> =
  | Kinds[K]['event']
  | { type: 'ready' }
  | { type: 'set' }
  | { type: 'listening'; url: string }
  | { type: 'refused'; reason: string }
  | { type: 'end'; ok: boolean; reason?: string };
type Run = { opening: Promise<string>; id?: string; closing?: boolean; unsubscribe?: () => void };

/** The most calls a list shows. */
export const shown = 500;
const lost = 'The server stopped unexpectedly. Start it again.';

function localServer<K extends LocalKind>(follow: ChatFollowHost, kind: K) {
  let view: LocalView<K> = { state: 'stopped', events: [], error: '' };
  let run: Run | undefined;
  const listeners = new Set<() => void>();
  function show(next: Partial<LocalView<K>>) {
    view = { ...view, ...next };
    for (const listener of listeners) listener();
  }
  async function end(mine: Run, error = '') {
    if (run !== mine || mine.closing) return;
    mine.closing = true;
    mine.unsubscribe?.();
    show({ state: 'stopping' });
    const id = await mine.opening.catch(() => undefined);
    let closed = true;
    if (id !== undefined)
      closed = await follow.close(id).then(
        () => true,
        () => false,
      );
    run = undefined;
    show({
      state: 'stopped',
      url: undefined,
      error: closed ? error : 'Could not confirm that the server stopped.',
    });
  }
  async function start(setup: Kinds[K]['setup']) {
    if (run) return;
    const mine: Run = { opening: Promise.resolve().then(() => follow.api(kind)) };
    run = mine;
    show({ state: 'starting', setup, events: [], error: '' });
    const fail = () => void end(mine, lost);
    function read(text: string) {
      if (mine.closing) return;
      let line: Line<K>;
      try {
        line = JSON.parse(text) as Line<K>;
      } catch {
        return fail();
      }
      if (line.type === 'ready') {
        if (mine.id) void follow.write(mine.id, JSON.stringify(setup)).catch(fail);
      } else if (line.type === 'listening') show({ state: 'running', url: line.url });
      else if (line.type === 'set') show({ error: '' });
      else if (line.type === 'refused') show({ error: line.reason });
      else if (line.type === 'end')
        void end(mine, line.ok ? '' : line.reason === 'lost' ? lost : line.reason);
      else {
        const events = [...view.events, line as Kinds[K]['event']];
        // A capture is saved whole.
        show({ events: kind === 'mock' ? events.slice(-shown) : events });
      }
    }
    try {
      mine.id = await mine.opening;
      if (mine.closing) return;
      const unsubscribe = await follow.onLine(mine.id, read);
      if (mine.closing) return unsubscribe();
      mine.unsubscribe = unsubscribe;
      await follow.ready(mine.id);
    } catch {
      fail();
    }
  }
  function tell(line: { condition: ApiMockCondition } | { reset: object }) {
    const mine = run;
    if (!mine?.id || view.state !== 'running') return;
    if ('condition' in line) show({ setup: { ...view.setup, ...line } as Kinds[K]['setup'] });
    void follow.write(mine.id, JSON.stringify(line)).catch(() => void end(mine, lost));
  }
  return {
    view: () => view,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    start: (setup: Kinds[K]['setup']) => void start(setup),
    tell,
    stop: () => {
      if (run) void end(run);
    },
  };
}

type Servers = { [K in LocalKind]: ReturnType<typeof localServer<K>> };
const hosts = new WeakMap<ChatFollowHost, Servers>();

/** The servers of one host. They outlive the screen, so leaving API Studio does not stop them. */
export function localServers(follow: ChatFollowHost): Servers {
  let servers = hosts.get(follow);
  if (!servers) {
    servers = { mock: localServer(follow, 'mock'), capture: localServer(follow, 'capture') };
    hosts.set(follow, servers);
  }
  return servers;
}
