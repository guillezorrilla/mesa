import type { CompanyBotLook } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall, useOptional } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';

/**
 * The company's bots New bot can start from, and the whole of `item`, the one that is open, as it
 * would be installed as `name` in `project`.
 */
export function useCompanyBots(of: { item?: string; name: string; project?: string }) {
  const call = useCall();
  const { data } = useOptional('library.bots');
  const { item, project } = of;
  const name = useDebouncedValue(of.name, 200);
  const [read, setRead] = useState<{
    item: string;
    of: string;
    look?: CompanyBotLook;
    failed?: string;
  }>();
  const [looks, setLooks] = useState(0);
  const key = (name: string) => JSON.stringify([item, name, project, looks]);
  const wanted = key(name);
  useEffect(() => {
    if (!item || !name) return;
    let current = true;
    void call('library.bot', { item, name, project }).then(
      (reply) =>
        current &&
        setRead({
          item,
          of: wanted,
          ...(reply.ok ? { look: reply.data } : { failed: reply.error.message }),
        }),
    );
    return () => {
      current = false;
    };
  }, [call, item, name, project, wanted]);
  const shown = read?.item === item ? read : undefined;
  return {
    company: data?.company,
    bots: data?.bots ?? [],
    /** The open one's row. */
    open: data?.bots.find((bot) => bot.name === item),
    look: shown?.look,
    /** Why it does not read, or cannot be installed so. */
    refused: shown?.failed ?? shown?.look?.refused ?? undefined,
    /** What is shown is what would be installed. */
    ready: !!shown?.look && !shown.look.refused && shown.of === key(of.name),
    /** Reads it again: the library's text may have changed. */
    again: () => setLooks((n) => n + 1),
  };
}
export type CompanyBotsHere = ReturnType<typeof useCompanyBots>;
