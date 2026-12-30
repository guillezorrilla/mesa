import { directUrls, type MacPath, pathOfUrl, storedDirectUrl } from './direct.js';
import type { PhoneMessage } from './envelope.js';
import type { Mailbox } from './mailbox.js';

/** How long a dial may take. */
export const DIAL_MS = 1000;
/** Only the first dial can hold ordinary sends off the relay (#1129), this long (orca's grace). */
export const HEAD_START_MS = 450;
const FAST_RETRY_MS = 15_000;
export const RETRY_MS = 60_000;

/** One Mac's direct path. Only a sealed ready earns a place in the Pairing's Keychain item. */
export function directPath(
  deps: { wait: (ms: number) => Promise<void>; now: () => number },
  box: Pick<Mailbox, 'dial' | 'undial' | 'askDirect' | 'release'>,
  on: { path: (path: MacPath) => void; remember?: (url: string | undefined) => void },
  stored?: string,
) {
  let kept = storedDirectUrl(stored);
  let path: MacPath = 'relay';
  let running = false;
  let dialing = false;
  let verifies = false;
  let hold = false;
  // While a remembered dial is pending, keep the latest offer for fallback.
  let advertised: string[] | undefined;
  // A network change, success or stop cancels all outstanding waits.
  let run = 0;
  const later = (ms: number, then: () => void) => {
    const mine = run;
    void deps.wait(ms).then(() => mine === run && running && then());
  };
  const go = (next: MacPath) => {
    if (next === path) return;
    path = next;
    on.path(path);
  };
  const remember = (url: string | undefined) => {
    if (kept === url) return;
    kept = url;
    on.remember?.(url);
  };
  const dial = (afterProbe = false) => {
    if (dialing) return;
    if (kept) box.dial([kept], hold, true);
    else if (advertised?.length) {
      if (verifies) box.dial(advertised, hold, true);
      else box.dial(advertised, hold);
      advertised = undefined;
    } else return;
    dialing = true;
    if (hold) later(HEAD_START_MS, box.release);
    hold = false;
    later(DIAL_MS, () => {
      dialing = false;
      box.undial();
      if (!kept && !afterProbe) return;
      remember(undefined);
      // A parallel probe leaves replies on the old socket. Claim the relay
      // once both the remembered dial and any replacement have failed.
      if (advertised?.length) dial(true);
      else box.askDirect();
    });
  };
  const relay = (immediate: boolean) => {
    run += 1;
    go('relay');
    const since = deps.now();
    const probe = (tryNow: boolean) => {
      // A late answer to the previous ask can still be dialing.
      if (!dialing) {
        advertised = tryNow ? [] : undefined;
        if (tryNow) dial();
        // Even on a drop, tell the Mac where to reply before the first retry.
        box.askDirect();
      }
      const delay = deps.now() - since < RETRY_MS ? FAST_RETRY_MS : RETRY_MS;
      later(delay, () => {
        hold = false;
        probe(true);
      });
    };
    probe(immediate);
  };
  const stop = () => {
    running = false;
    dialing = false;
    run += 1;
    box.undial();
    go('relay');
  };
  return {
    path: () => path,
    start() {
      running = true;
      hold = true;
      relay(true);
    },
    stop,
    /** A network change or missed direct pong supersedes any pending dial or retry. */
    nudge() {
      if (!running) return;
      stop();
      running = true;
      hold = false;
      relay(true);
    },
    heard(message: PhoneMessage) {
      if (!running || path !== 'relay' || !advertised || message.kind !== 'direct') return;
      verifies = message.verifies === true;
      advertised = directUrls(message);
      dial();
    },
    moved(url: string | undefined, verified = false) {
      if (!running) return;
      if (!url) {
        if (path !== 'relay') relay(false);
        return;
      }
      run += 1;
      dialing = false;
      if (verified) remember(url);
      go(pathOfUrl(url));
    },
    /** A call on the direct path got no answer: the path may be dead without a close. */
    suspect() {
      if (path !== 'relay') box.undial();
    },
  };
}
