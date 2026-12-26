import type { ShareBucketName } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { BucketSetupState } from './useBucketSetup';

const PAUSE_MS = 400;

/** Whether a new bucket's name is free, asked once the person stops typing. */
export function useNameCheck({ provider, make, options }: BucketSetupState) {
  const call = useCall();
  const name = options.bucket.trim();
  const [checked, setChecked] = useState<ShareBucketName>();
  useEffect(() => {
    if (make !== 'new' || provider === 'other' || !name) return;
    let current = true;
    const timer = setTimeout(async () => {
      const answer = await call('share.store.name', { provider, name });
      if (current && answer.ok) setChecked(answer.data);
    }, PAUSE_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [call, make, name, provider]);
  return checked?.name === name ? checked : undefined;
}
