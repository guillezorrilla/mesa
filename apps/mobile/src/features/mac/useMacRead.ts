import type { CallResult, PhoneCall } from '@mesa/core/phone';
import { startTransition, use, useRef, useState, useTransition } from 'react';
import { settled } from '@/lib/settled';
import type { KeptCall } from './kept/keptAnswers';
import { useAskKept } from './kept/useAskKept';
import { MacContext } from './macContext';
import { keepLast, type MacRead, tryCall } from './tryCall';

/**
 * One call's answer as a promise to `use()`; `again` asks anew quietly (a focus, a timer, after a
 * change) and `pull` for a person's pull to refresh, the only read `refreshing` shows: a spinner
 * for a read nobody pulled holds a list, and its large title, below an empty band while a slow
 * Mac answers. The last answer stays shown when a later read fails. Unpaired it answers nothing,
 * and another Mac to talk to (paired, or the first unpaired) is asked at once.
 */
export function useMacRead<M extends PhoneCall['method']>(
  call: Extract<PhoneCall, { method: M }>,
  {
    timeoutMs,
    showKept = false,
  }: {
    /** For a call that can take longer than most to answer, such as a large diff. */
    timeoutMs?: number;
    /** A tab's call: its kept answer (keptAnswers) shows at once while the Mac is asked. */
    showKept?: boolean;
  } = {},
) {
  type Answer = Promise<MacRead<CallResult<M>>>;
  const link = use(MacContext);
  const read = async (last?: Answer): Answer =>
    link
      ? keepLast(
          await tryCall(link, () =>
            // A long read (a large diff) is not asked twice: its wait is already long.
            timeoutMs === undefined ? link.read(call) : link.call(call, timeoutMs),
          ),
          last,
        )
      : {};
  /** What a Mac's screen starts with: its kept answer, still to be asked again, or a first read. */
  const first = (): { answer: Answer; stale: boolean } => {
    const kept = showKept ? link?.kept(call as KeptCall) : undefined;
    return kept
      ? {
          answer: settled({ result: kept.result as CallResult<M>, keptAt: kept.at }),
          stale: true,
        }
      : { answer: read(), stale: false };
  };
  const [{ answer, stale }, setShown] = useState(first);
  const [readMac, setReadMac] = useState(link);
  if (readMac !== link) {
    setReadMac(link);
    setShown(first());
  }
  const latest = useRef<Answer | null>(null);
  const [refreshing, startPull] = useTransition();
  // The promise is made here, not in an updater, which React may run again while it suspends.
  const ask = (start: typeof startTransition) => {
    const next = read(answer);
    latest.current = next;
    start(async () => {
      const result = await next;
      if (latest.current !== next) return;
      startTransition(() =>
        setShown((current) =>
          current.answer === answer ? { answer: settled(result), stale: false } : current,
        ),
      );
    });
  };
  useAskKept(stale, () => ask(startTransition), link);
  return { answer, again: () => ask(startTransition), pull: () => ask(startPull), refreshing };
}
