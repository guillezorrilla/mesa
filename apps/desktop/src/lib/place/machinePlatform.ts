import type { Platform } from '../bridge/platform';
import { notReached } from './machineBridge';

/** A path on the machine asked for in place of the Mac's own picker; null is a cancel. */
export type AskedPath = { kind: 'folder' | 'file'; answer: (path: string | null) => void };

/** What the OS does for a machine's screens: what is only of the Mac is left out or asked for. */
export function machinePlatform(
  machine: string,
  there: Platform,
  ask: (asked: AskedPath) => void,
): Platform {
  // The Mac's picker shows the Mac's folders, so the path is typed.
  const pick = (kind: AskedPath['kind']) => () =>
    new Promise<string | null>((answer) => ask({ kind, answer }));
  const reached =
    <Rest extends unknown[], T>(
      open: (session: string, url: string, ...rest: Rest) => Promise<T>,
    ) =>
    async (session: string, url: string, ...rest: Rest) => {
      const why = notReached(url, machine);
      if (why) throw new Error(why);
      return open(session, url, ...rest);
    };
  return {
    ...there,
    pickFolder: pick('folder'),
    pickFile: pick('file'),
    browser: {
      ...there.browser,
      open: reached(there.browser.open),
      navigate: reached(there.browser.navigate),
    },
    // A file of the Mac's has no path there.
    fileDrops: { onDrop: async () => () => {} },
    // Its folders are not on this Mac to watch.
    files: { onChanged: async () => () => {} },
    // Its sessions go on while the Mac sleeps.
    awake: {
      hold: () => Promise.reject(new Error('not for a machine')),
      release: async () => {},
    },
  };
}
