import { useEffect, useEffectEvent, useRef } from 'react';
import { Muted } from '@/components/text/Muted';
import { useNear } from '@/lib/window/useNear';

/** The end of a page of commits: coming near it asks for the next one. */
export function PageEnd(props: { onNear: () => void }) {
  const element = useRef<HTMLDivElement>(null);
  const near = useNear(element, 400);
  const onNear = useEffectEvent(() => props.onNear());
  useEffect(() => {
    if (near) onNear();
  }, [near]);
  return (
    <div ref={element}>
      <Muted size="xs" className="px-4 py-3">
        Reading older commits...
      </Muted>
    </div>
  );
}
