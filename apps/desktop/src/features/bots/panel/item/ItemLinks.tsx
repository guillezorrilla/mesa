import type { BotItemDetail } from '@mesa/core';
import type { ReactNode } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { useNow } from '@/lib/time/useNow';
import { useNavigate } from '@/lib/window/useNavigate';
import { linkName } from '../../activity/entryWords';
import { LinkIcon } from '../../activity/LinkIcon';
import { stamp } from '../../when';
import { ItemSection } from './ItemSection';

const ROW =
  'flex w-full min-w-0 items-center gap-2.5 rounded-md px-2 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring';

/** What tells a link from another to the same host: its path. */
function pathOf(url: string) {
  const host = linkName(url);
  const at = url.indexOf(`://${host}/`);
  return at < 0 ? '' : url.slice(at + host.length + 4);
}

/** The sessions that worked on the item and the pages it points at, one a line. */
export function ItemLinks({ item }: { item: BotItemDetail }) {
  const now = useNow();
  const navigate = useNavigate();
  const { workers, links } = item;
  if (workers.length + links.length === 0) return null;
  const names = [workers.length > 0 && 'Workers', links.length > 0 && 'Links'].filter(Boolean);
  const linkedAt = (url: string) =>
    item.activity.find((entry) => entry.kind === 'link' && entry.url === url)?.at;
  return (
    <ItemSection name={names.join(' and ').replace('and L', 'and l')}>
      <ul aria-label="Workers and links" className="-mx-2">
        {workers.map((worker) => (
          <li key={worker.id}>
            <button
              type="button"
              className={ROW}
              onClick={() => navigate?.({ kind: 'session', id: worker.id })}
            >
              {worker.state && <StateIcon state={worker.state} />}
              <span className="truncate">{worker.name ?? worker.id}</span>
            </button>
          </li>
        ))}
        {links.map(({ url, kind }) => (
          <li key={url}>
            <ExternalLink href={url} className={ROW}>
              <LinkIcon kind={kind} />
              <span className="max-w-[60%] shrink-0 truncate" title={url}>
                {linkName(url)}
              </span>
              <Detail>{pathOf(url)}</Detail>
              <When at={linkedAt(url)} now={now} />
            </ExternalLink>
          </li>
        ))}
      </ul>
    </ItemSection>
  );
}

const Detail = ({ children }: { children: ReactNode }) => (
  <span className="min-w-0 flex-1 truncate text-muted-foreground text-xs">{children}</span>
);

const When = ({ at, now }: { at: string | undefined; now: number }) =>
  at && (
    <time dateTime={at} className="shrink-0 text-muted-foreground text-xs tabular-nums">
      {stamp(at, now)}
    </time>
  );
