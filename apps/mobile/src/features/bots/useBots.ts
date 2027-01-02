import type { CallResult } from '@mesa/core/phone';
import { useRef, useState } from 'react';
import type { Mac } from '../mac/macsContext';
import { type MacRead, tryCall } from '../mac/tryCall';

/** A slow or older Mac never holds up sessions or another Mac's bots. */
export function useBots(macs: Mac[]) {
  const [answers, setAnswers] = useState<Record<string, MacRead<CallResult<'bots'>>>>({});
  const latest = useRef(new Map<string, Promise<unknown>>());
  const refresh = (only?: string) => {
    for (const { id, link } of macs) {
      if (only && only !== id) continue;
      const next = tryCall(link, () => link.call({ method: 'bots' }));
      latest.current.set(id, next);
      void next.then((answer) => {
        if (latest.current.get(id) !== next) return;
        setAnswers((all) => ({ ...all, [id]: { result: all[id]?.result, ...answer } }));
      });
    }
  };
  const rows = macs.flatMap(({ id }) =>
    (answers[id]?.result?.bots ?? []).map((bot) => ({ ...bot, mac: id })),
  );
  const groups = macs.flatMap(({ id }) =>
    (answers[id]?.result?.groups ?? []).map((group) => ({ ...group, mac: id })),
  );
  return { rows, groups, refresh, answers };
}
