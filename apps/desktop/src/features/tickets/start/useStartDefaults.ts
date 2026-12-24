import type { TicketDefaults } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useRun } from '@/lib/calls/useCommand';

/** The project a ticket of `scope` last started in; undefined until read, null when none did. */
export function useLastProject(scope: string | undefined) {
  const run = useRun();
  const [last, setLast] = useState<string | null>();
  useEffect(() => {
    if (!scope) return;
    let current = true;
    void run('tickets.lastProject', { scope }).then((read) => {
      if (current) setLast(read?.project ?? null);
    });
    return () => {
      current = false;
    };
  }, [run, scope]);
  return last;
}

/** `project`'s saved defaults for a session on a ticket; undefined until read, or with none. */
export function useTicketDefaults(project: string | undefined): TicketDefaults | undefined {
  const run = useRun();
  const [read, setRead] = useState<{ of: string; defaults: TicketDefaults }>();
  useEffect(() => {
    if (!project) return;
    let current = true;
    void run('tickets.defaults', { project, change: {} }).then((defaults) => {
      if (current && defaults) setRead({ of: project, defaults });
    });
    return () => {
      current = false;
    };
  }, [run, project]);
  return read && read.of === project ? read.defaults : undefined;
}
