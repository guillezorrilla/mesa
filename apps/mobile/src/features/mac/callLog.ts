import { MacCallError, type MacPath } from '@mesa/core/phone';

/** One call to the Mac: its name, how long it took, its path and how it ended, never what it said. */
export type LoggedCall = {
  kind: 'call';
  at: number;
  method: string;
  ms: number;
  path: MacPath;
  /** `failed` is the Mac's own error, so it did answer. */
  outcome: 'answered' | 'failed' | 'timeout' | 'lost' | 'local';
};
/** The line to the Mac closed by itself and was dialed again, `times` in a row. */
export type Redial = { kind: 'redial'; at: number; lost: 'relay' | 'direct'; times: number };
export type LineEvent = LoggedCall | Redial;

/** How many calls are remembered; a redial goes with the calls around it. */
const NEWEST = 20;

const newest = (events: LineEvent[]) => {
  const calls = events.filter((event) => event.kind === 'call');
  const oldest = calls[NEWEST - 1];
  return oldest ? events.slice(0, events.indexOf(oldest) + 1) : events;
};

/** How the line to one Mac did lately, newest first, in memory alone. */
export function callLog(now: () => number) {
  let events: LineEvent[] = [];
  let pauses = 0;
  const listeners = new Set<() => void>();
  const add = (event: LineEvent, rest = events) => {
    events = newest([event, ...rest]);
    for (const listener of listeners) listener();
  };
  return {
    events: () => events,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Runs a call and logs how it went; one the phone itself hung up on (`paused`) says nothing. */
    async timed<T>(method: string, path: () => MacPath, run: () => Promise<T>): Promise<T> {
      const at = now();
      const asked = path();
      const before = pauses;
      const log = (outcome: LoggedCall['outcome'], taken: MacPath) => {
        if (before === pauses)
          add({ kind: 'call', at, method, ms: now() - at, path: taken, outcome });
      };
      try {
        const result = await run();
        log('answered', path());
        return result;
      } catch (error) {
        // A timeout on the direct path has already moved the line to the relay: name the path asked.
        log(error instanceof MacCallError ? error.reason : 'local', asked);
        throw error;
      }
    },
    /** The relay's socket, or the direct one, closed without the phone asking. */
    redialed(lost: Redial['lost']) {
      const [last, ...rest] = events;
      if (last?.kind === 'redial' && last.lost === lost)
        add({ ...last, at: now(), times: last.times + 1 }, rest);
      else add({ kind: 'redial', at: now(), lost, times: 1 });
    },
    /** The phone lets the line go (the app left the front): calls still waiting are no fault of it. */
    paused() {
      pauses += 1;
    },
  };
}

export type CallLog = ReturnType<typeof callLog>;
