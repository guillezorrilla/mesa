import type { CallResult, PhoneCall } from '@mesa/core/phone';
import { startTransition, use, useState } from 'react';
import { settled } from '../../lib/settled';
import type { KeptCall } from './kept/keptAnswers';
import { useAskKept } from './kept/useAskKept';
import { MacContext } from './macContext';
import { keepLast, type MacRead, tryCall } from './tryCall';

/** All renders for one Mac share the last answer, even callbacks saved before a refresh. */
export function refreshRead<T extends { error?: string }>(last: Promise<T>) {
  let latest: Promise<T>;
  return async (next: Promise<T>) => {
    latest = next;
    const result = await keepLast(await next, last);
    if (latest !== next) return;
    last = settled(result);
    return { answer: last };
  };
}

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
  const read = (): Answer =>
    link
      ? tryCall(link, () =>
          // A long read (a large diff) is not asked twice: its wait is already long.
          timeoutMs === undefined ? link.read(call) : link.call(call, timeoutMs),
        )
      : Promise.resolve({});
  /** What a Mac's screen starts with: its kept answer, still to be asked again, or a first read. */
  const first = () => {
    const kept = showKept ? link?.kept(call as KeptCall) : undefined;
    const answer: Answer = kept
      ? settled({ result: kept.result as CallResult<M>, keptAt: kept.at })
      : read();
    return { link, answer, stale: !!kept, refresh: refreshRead(answer) };
  };
  const [shown, setShown] = useState(first);
  const [pulling, setPulling] = useState<Answer>();
  if (shown.link !== link) {
    setShown(first());
    setPulling(undefined);
  }
  const { answer, stale, refresh } = shown;
  const ask = (pull: boolean) => {
    const request = read();
    if (pull) setPulling(request);
    // Waiting inside a transition would delay unrelated actions until this Mac answers.
    return refresh(request).then((next) => {
      if (pull) setPulling((current) => (current === request ? undefined : current));
      if (!next) return;
      startTransition(() =>
        setShown((current) =>
          current.refresh === refresh ? { ...current, ...next, stale: false } : current,
        ),
      );
    });
  };
  const again = () => ask(false);
  useAskKept(stale, again, link);
  return { answer, again, pull: () => ask(true), refreshing: !!pulling };
}
