const ROWS = ['w-2/5', 'w-1/2', 'w-1/3', 'w-2/5', 'w-1/4'];

/** The queue's rows while it is first read. */
export function QueueSkeleton() {
  return (
    <div role="status" data-testid="queue-loading">
      <span className="sr-only">Reading pull requests...</span>
      <div aria-hidden className="animate-pulse motion-reduce:animate-none">
        {ROWS.map((width, at) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: The rows are fixed.
          <div key={at} className="flex h-16 items-center gap-3 border-b px-2">
            <span className="size-8 shrink-0 rounded-full bg-muted" />
            <span className="grid flex-1 gap-2">
              <span className={`h-3 rounded bg-muted ${width}`} />
              <span className="h-2.5 w-1/4 rounded bg-muted/70" />
            </span>
            <span className="h-3 w-24 rounded bg-muted/70" />
            <span className="h-3 w-24 rounded bg-muted/70" />
            <span className="h-8 w-28 rounded-md bg-muted" />
          </div>
        ))}
      </div>
    </div>
  );
}
