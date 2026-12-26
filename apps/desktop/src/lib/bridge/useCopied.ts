import { useEffect, useState } from 'react';
import { usePlatform } from './MesaRoot';

/** How long Copied shows, in ms. */
const COPIED_MS = 2000;

/** Copy on the app's pasteboard, and what its button says after: `copied` for a moment, or `failed`. */
export function useCopied() {
  const { clipboard } = usePlatform();
  // A new object for each copy, so a second one shows as long as the first.
  const [copied, setCopied] = useState<object>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(undefined), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);
  const copy = (value: string) => {
    setFailed(false);
    void clipboard.write(value).then(
      () => setCopied({}),
      () => {
        setCopied(undefined);
        setFailed(true);
      },
    );
  };
  return { copied: copied !== undefined, failed, copy };
}
