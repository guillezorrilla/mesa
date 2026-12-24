import type { ReactNode } from 'react';
import { PlaceText } from '@/lib/place/PlaceText';
import { usePlace } from '@/lib/place/usePlace';
import { wordsOn } from '@/lib/place/words';

/** Under a heading, the very files a proposal would send. */
export function LeavingSection({ children }: { children: ReactNode }) {
  const { machine } = usePlace();
  return (
    <section aria-label={wordsOn('What leaves this Mac', machine)} className="space-y-2">
      <h3 className="font-medium text-sm">
        <PlaceText>What leaves this Mac</PlaceText>
      </h3>
      {children}
    </section>
  );
}
