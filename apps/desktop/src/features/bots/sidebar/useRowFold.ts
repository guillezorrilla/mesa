import { useKept } from '@/lib/keptValue';

/**
 * Whether the row kept under `key` is unfolded, and its toggle. One that is `open` unfolds by
 * itself and another is folded, unless the person said otherwise; only that is kept.
 */
export function useRowFold(key: string, open: boolean) {
  const [kept, keep] = useKept(key);
  const unfolded = open ? kept !== 'folded' : kept === 'unfolded';
  const toggle = () => {
    if (unfolded) keep(open ? 'folded' : undefined);
    else keep(open ? undefined : 'unfolded');
  };
  return [unfolded, toggle] as const;
}
