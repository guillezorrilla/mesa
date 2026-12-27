import { startTransition, useActionState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { DataOf } from '@/lib/client';

// Ordinary reads are cached. Check access again each time the excerpt opens.
export function useCaptureSource(path: string, version: string) {
  const call = useCall();
  const [state, toggle, busy] = useActionState(
    async (previous: { source?: DataOf<'vault.source'>; error?: string }) => {
      if (previous.source) return {};
      const result = await call('vault.source', { path });
      if (!result.ok) return { error: result.error.message };
      if (result.data.version !== version)
        return { error: 'The note changed. Reopen it to check the source.' };
      return { source: result.data };
    },
    {},
  );
  return { ...state, busy, toggle: () => startTransition(toggle) };
}
