import { useEffect, useEffectEvent, useRef } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useNear } from '@/lib/window/useNear';

/** The end of a page of commits: coming near it asks for the next one, and a click does after it failed. */
export function PageEnd(props: { failed: boolean; onNext: () => void }) {
  const element = useRef<HTMLDivElement>(null);
  const near = useNear(element, 400);
  const onNear = useEffectEvent(() => props.onNext());
  useEffect(() => {
    if (near) onNear();
  }, [near]);
  return (
    <div ref={element} className="px-4 py-3">
      {props.failed ? (
        <Button size="sm" variant="outline" onClick={props.onNext}>
          Read older commits again
        </Button>
      ) : (
        <Muted size="xs">Reading older commits...</Muted>
      )}
    </div>
  );
}
