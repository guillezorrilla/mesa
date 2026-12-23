import { Button } from '@/components/ui/button';
import type { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** Looks for a newer version of the library at once, as one of its caller's actions. */
export function LookNow(props: ReturnType<typeof useAct> & { onChanged: () => void }) {
  const run = useRun();
  const look = () =>
    props.act(async () => {
      if (await run('library.take')) props.onChanged();
      return undefined;
    });
  return (
    <Button size="sm" variant="outline" disabled={props.acting} onClick={() => void look()}>
      Look now
    </Button>
  );
}
