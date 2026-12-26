import type { VaultHealth } from '@mesa/core';
import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

/**
 * The vault's health, checked when asked: its report, or why it could not be checked. Not an
 * action: React holds one pending until every other ends, so a check left behind would hold the next.
 */
export function useVaultHealth() {
  const call = useCall();
  const [report, setReport] = useState<VaultHealth>();
  const [error, setError] = useState<string>();
  const [checking, setChecking] = useState(false);
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const check = async () => {
    setChecking(true);
    setReport(undefined);
    setError(undefined);
    const result = await call('vault.health');
    if (!active.current) return;
    setChecking(false);
    if (result.ok) setReport(result.data);
    else setError(result.error.message);
  };
  return { report, error, checking, check };
}
