import type { MacPath } from './direct.js';
import { directPath } from './direct-path.js';
import type { PhoneMessage } from './envelope.js';
import { type ConnectSocket, type MailboxEnd, mailbox } from './mailbox.js';
import { MacCallError, macCalls } from './requests.js';
import type { CallResult, PhoneCall } from './rpc.js';

/**
 * The phone's line to one Mac (ADR-0027): the Pairing's mailbox, its calls, and the path the boxes
 * take (directPath, #1129). The app's macLink and the tests run the same one. `message` hears
 * every message from the Mac, responses included, after their calls settled.
 */
export function phoneLine(
  deps: {
    connect: ConnectSocket;
    now: () => Date;
    wait: (ms: number) => Promise<void>;
    newId: () => string;
  },
  end: MailboxEnd & { directUrl?: string },
  on: {
    message?: (message: PhoneMessage) => void;
    path?: (path: MacPath, timedOut: boolean) => void;
    /** The broker's socket needs a reconnect. */
    closed?: () => void;
    relayLost?: () => void;
    taken?: (seq: number) => void;
    offline?: (value: boolean) => void;
    remember?: (url: string | undefined) => void;
  },
) {
  let generation = 0;
  const box = mailbox(deps, end, {
    message: (message) => {
      paths.heard(message);
      calls.settle(message);
      on.message?.(message);
    },
    offline: on.offline,
    lostDirect: () => paths.nudge(),
    lost: (id) => calls.lost(id),
    direct: (url, verified) => {
      generation++;
      paths.moved(url, verified);
    },
    closed: on.closed,
    relayLost: on.relayLost,
    ...(on.taken ? { taken: on.taken } : {}),
  });
  const calls = macCalls({
    send: box.send,
    newId: deps.newId,
    wait: deps.wait,
  });
  let timedOut = false;
  const paths = directPath(
    { wait: deps.wait, now: () => deps.now().getTime() },
    box,
    { path: (path) => on.path?.(path, timedOut), remember: on.remember },
    end.directUrl,
  );
  let open = false;
  return {
    /** Asks the Mac; a call the direct path leaves unanswered drops that path for the relay. */
    call: <M extends PhoneCall['method']>(
      call: Extract<PhoneCall, { method: M }>,
      timeoutMs?: number,
    ): Promise<CallResult<M>> => {
      // The first call may wait for a dial and leave on a different connection.
      let sentOn: number | undefined;
      const answer = calls.call(call, timeoutMs, () => {
        sentOn = generation;
      });
      return answer.catch((error) => {
        if (sentOn === generation && error instanceof MacCallError && error.reason === 'timeout') {
          // undial reports its path change synchronously. The call already records this timeout.
          timedOut = true;
          try {
            paths.suspect();
          } finally {
            timedOut = false;
          }
        }
        throw error;
      });
    },
    /** Opens the broker's socket (again after a drop) and starts looking for a direct path. */
    connect() {
      box.connect();
      if (open) return;
      open = true;
      paths.start();
    },
    /** Retire the old relay before undial can flush calls or ask for new addresses. */
    nudge() {
      if (!open) return;
      box.redial();
      paths.nudge();
    },
    /** Lets both paths go. */
    close() {
      open = false;
      box.close();
      paths.stop();
    },
    /** The path the boxes take now. */
    path: () => paths.path(),
  };
}
