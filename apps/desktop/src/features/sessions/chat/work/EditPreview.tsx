import { cn } from '@/lib/utils';

export function EditPreview({ lines }: { lines: string[] }) {
  return (
    <pre className="max-h-72 overflow-auto rounded-md border bg-card py-1 font-mono text-foreground text-xs leading-5">
      {lines.map((line, i) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: immutable hunk with repeated lines.
          key={i}
          className={cn(
            'block min-w-full w-fit px-2',
            line.startsWith('+') && 'bg-state-idle/10 text-state-idle',
            line.startsWith('-') && 'bg-state-failed/10 text-state-failed',
          )}
        >
          {line}
        </span>
      ))}
    </pre>
  );
}
