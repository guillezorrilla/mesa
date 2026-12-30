import { cn } from '@/lib/utils';
import { methodColor } from '../editor/methodColor';

/** One operation as its coloured method and its path, as in the library. */
export function Operation({ route }: { route: string }) {
  const [method = '', ...path] = route.split(' ');
  return (
    <span className="flex min-w-0 items-baseline gap-2 font-mono text-xs">
      <span className={cn('w-14 shrink-0 font-semibold', methodColor(method))}>{method}</span>{' '}
      <span className="min-w-0">{path.join(' ')}</span>
    </span>
  );
}
