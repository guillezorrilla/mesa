import { type CallResult, callResults, type PhoneCall } from '@mesa/core/phone';
import { keptFile, type TextFile } from '../../../lib/keptFile';

/**
 * The calls whose last answer is kept, the tabs' and the session opened last, and the most bytes of
 * each: 1 MB a Mac in all, most of it the conversation's. A larger answer is not kept.
 */
const MAX_BYTES = {
  sessions: 100_000,
  inbox: 100_000,
  usage: 100_000,
  prs: 100_000,
  session: 600_000,
};
export type KeptMethod = keyof typeof MAX_BYTES;
const KEPT = Object.keys(MAX_BYTES) as KeptMethod[];
export type KeptCall = Extract<PhoneCall, { method: KeptMethod }>;
/** An answer as last given, and when. */
export type KeptAnswer<M extends KeptMethod> = { at: number; result: CallResult<M> };

const isKept = (method: string): method is KeptMethod => method in MAX_BYTES;

/** `result` as it is kept: a session's without its terminal output, which never is. */
const withoutOutput = (result: object) => ('tail' in result ? { ...result, tail: [] } : result);

/** The answer a file holds; undefined when this version of the app cannot read it. */
const parse = (method: KeptMethod) => (text: string) => {
  try {
    const { at, result } = JSON.parse(text);
    const read = callResults[method].safeParse(result);
    if (read.success && typeof at === 'number')
      return { at, result: read.data } as KeptAnswer<KeptMethod>;
  } catch {}
  return undefined;
};

/**
 * Each paired Mac's last answers, one file per call (`open` gives the file of a name), so a screen
 * shows them at once while the Mac is asked again.
 */
export function keptAnswers(open: (name: string) => TextFile, now: () => number) {
  const files = new Map<string, ReturnType<typeof load>>();
  const dropped = new Set<string>();
  const load = (name: string, method: KeptMethod) => {
    const file = keptFile(open(name), parse(method), undefined, MAX_BYTES[method]);
    if (!file.get()) {
      // A fresh answer can overwrite an incompatible file even if removal fails.
      try {
        file.remove();
      } catch {}
    }
    return file;
  };
  const filename = (mac: string, method: KeptMethod) => `answer-${mac}-${method}.json`;
  const fileOf = (mac: string, method: KeptMethod) => {
    const name = filename(mac, method);
    const file = files.get(name) ?? load(name, method);
    files.set(name, file);
    return file;
  };
  return {
    /** Keeps `result` when `call` is one of KEPT; a full disk loses only the copy. */
    keep<M extends PhoneCall['method']>(mac: string, call: { method: M }, result: CallResult<M>) {
      if (!isKept(call.method) || dropped.has(mac)) return;
      try {
        fileOf(mac, call.method).set({
          at: now(),
          result: withoutOutput(result),
        } as KeptAnswer<KeptMethod>);
      } catch {}
    },
    /** The last answer to `call`; for `session`, only when that session was the last one read. */
    get<M extends KeptMethod>(
      mac: string,
      call: Extract<KeptCall, { method: M }>,
    ): KeptAnswer<M> | undefined {
      if (dropped.has(mac)) return undefined;
      const asked: KeptCall = call;
      let kept: KeptAnswer<KeptMethod> | undefined;
      try {
        kept = fileOf(mac, asked.method).get();
      } catch {
        return undefined;
      }
      if (asked.method === 'session' && (kept as KeptAnswer<'session'>)?.result.row.id !== asked.id)
        return undefined;
      return kept as KeptAnswer<M> | undefined;
    },
    /** Removes an unpaired Mac's answers; one still on its way is not kept. */
    drop(mac: string) {
      dropped.add(mac);
      for (const method of KEPT) {
        const name = filename(mac, method);
        files.delete(name);
        const file = open(name);
        if (file.exists) file.delete();
      }
    },
  };
}

export type KeptAnswers = ReturnType<typeof keptAnswers>;
