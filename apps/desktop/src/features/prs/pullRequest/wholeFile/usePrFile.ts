import type { PrFileText, Result } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';

/**
 * One file as it is at the pull request's head; undefined while it is first read. Another `path` is
 * another mount. A file too
 * large or not text is an answer to show in its place, so no failure is a toast.
 */
export function usePrFile({ project, number }: PrRef, path: string) {
  const call = useCall();
  const [read, setRead] = useState<Result<PrFileText>>();
  const [tries, setTries] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another try reads it again.
  useEffect(() => {
    let shown = true;
    void call('prs.file', { project, number, path }).then((result) => {
      // Read again when a kept screen is shown again: text already there outlives a failed read.
      if (shown) setRead((was) => (was?.ok && !result.ok ? was : result));
    });
    return () => {
      shown = false;
    };
  }, [call, project, number, path, tries]);
  const retry = () => {
    setRead(undefined);
    setTries(tries + 1);
  };
  return { read, retry };
}
