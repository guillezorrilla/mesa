import { ExternalLink } from '@/components/controls/ExternalLink';
import { FileChips } from '@/features/sessions/chat/composer/FileChips';
import { useNow } from '@/lib/time/useNow';
import { useNavigate } from '@/lib/window/useNavigate';
import {
  entryWords,
  type ItemEntry,
  linkName,
  type Part,
  telling,
} from '../../../activity/entryWords';
import { stamp } from '../../../when';

/** Links added in a row as one entry, at the last one's time: ItemLinks lists each with its own. */
function linksAsOne(entries: readonly ItemEntry[]) {
  const shown: (ItemEntry & { links?: number })[] = [];
  for (const entry of entries) {
    const last = shown.at(-1);
    if (entry.kind === 'link' && last?.kind === 'link')
      shown[shown.length - 1] = { ...entry, links: (last.links ?? 1) + 1 };
    else shown.push(entry);
  }
  return shown;
}

/** Everything that happened to an item, oldest first, each line with its time. */
export function Timeline({ activity }: { activity: readonly ItemEntry[] }) {
  const now = useNow();
  const navigate = useNavigate();
  const part = (entry: ItemEntry & { links?: number }, each: Part) => {
    if (typeof each === 'string') return each;
    if (each.of === 'item') return 'this item';
    const { worker, url, links } = entry;
    if (links) return `${links} pages`;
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
  const entries = linksAsOne(telling(activity, () => ''));
  return (
    <ol aria-label="Activity">
      {entries.map((entry, at) => {
        const { icon: Icon, ink = 'text-muted-foreground', parts, said } = entryWords(entry);
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: entries are only ever added at the end
          <li key={at} className="relative flex gap-3 pb-3.5 text-sm last:pb-0">
            {at < entries.length - 1 && (
              <span aria-hidden className="absolute top-5 bottom-0.5 left-2 w-px bg-border" />
            )}
            <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${ink}`} />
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
              {said && <p className="whitespace-pre-wrap break-words text-xs">{said}</p>}
              {entry.files && (
                <div className="mt-1 flex flex-wrap gap-1">
                  <FileChips files={entry.files} />
                </div>
              )}
            </div>
            <time
              dateTime={entry.at}
              className="shrink-0 text-muted-foreground text-xs leading-5 tabular-nums"
            >
              {stamp(entry.at, now)}
            </time>
          </li>
        );
      })}
    </ol>
  );
}
