import type { BotItemDetail } from '@mesa/core';
import { ExternalLink } from '@/components/ExternalLink';
import { useNavigate } from '@/lib/useNavigate';
import { entryWords, linkName, type Part, telling } from '../../activity/entryWords';

type Entry = BotItemDetail['activity'][number];
const time = (at: string) => {
  const day = new Date(at);
  const clock = day.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  return day.toDateString() === new Date().toDateString()
    ? clock
    : `${day.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}, ${clock}`;
};

/** Everything that happened to an item, oldest first, each line with its time. */
export function Timeline({ activity }: { activity: readonly Entry[] }) {
  const navigate = useNavigate();
  const part = (entry: Entry, each: Part) => {
    if (typeof each === 'string') return each;
    if (each.of === 'item') return 'this item';
    const { worker, url } = entry;
    if (each.of === 'worker')
      return (
        <button
          type="button"
          className="font-medium text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-ring"
          onClick={() => worker && navigate?.({ kind: 'session', id: worker })}
        >
          {entry.workerName ?? worker}
        </button>
      );
    return (
      url && (
        <ExternalLink href={url} className="font-medium text-foreground hover:underline">
          {linkName(url)}
        </ExternalLink>
      )
    );
  };
  const entries = telling(activity, () => '');
  return (
    <ol aria-label="Activity">
      {entries.map((entry, at) => {
        const { icon: Icon, parts, said } = entryWords(entry);
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: entries are only ever added at the end
          <li key={at} className="relative flex gap-3 pb-3.5 text-sm last:pb-0">
            {at < entries.length - 1 && (
              <span aria-hidden className="absolute top-5 bottom-0.5 left-2 w-px bg-border" />
            )}
            <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
            <div className="min-w-0 flex-1 text-muted-foreground">
              <p>
                {parts.map((each, i) => (
                  // biome-ignore lint/suspicious/noArrayIndexKey: the words of one fixed line
                  <span key={i}>
                    {i > 0 && ' '}
                    {part(entry, each)}
                  </span>
                ))}
              </p>
              {said && <p className="break-words text-xs">{said}</p>}
            </div>
            <time
              dateTime={entry.at}
              className="shrink-0 text-muted-foreground text-xs tabular-nums"
            >
              {time(entry.at)}
            </time>
          </li>
        );
      })}
    </ol>
  );
}
