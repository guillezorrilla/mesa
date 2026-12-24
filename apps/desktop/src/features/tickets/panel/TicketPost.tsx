import { timeAgo } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { useNow } from '@/lib/time/useNow';

/** Links in a ticket's text open in the browser, never in the app. */
const link = (href: string, children: ReactNode) => (
  <ExternalLink href={href}>{children}</ExternalLink>
);

/** What someone wrote on a ticket, its description or a comment: who and when, then the text. */
export function TicketPost(props: {
  author?: string | undefined;
  /** What the author did, such as commented. */
  did: string;
  /** When, ISO 8601. */
  at?: string | undefined;
  text: string;
  /** Said in place of no text. */
  none: string;
  /** Under a line at its foot: the ticket's fields. */
  footer?: ReactNode;
}) {
  const now = useNow();
  const { author, at } = props;
  return (
    <article className="grid gap-2.5 rounded-lg border bg-card px-4 py-3.5">
      {author && (
        <header className="flex min-w-0 items-center gap-2 text-xs">
          <PersonAvatar name={author} />
          <span className="truncate font-medium text-[13px]">{author}</span>
          <span className="shrink-0 text-muted-foreground">
            {props.did} {at && timeAgo(at, now)}
          </span>
        </header>
      )}
      <div className="min-w-0 max-w-[72ch] break-words text-sm leading-relaxed [&_:is(h1,h2,h3,h4)]:mt-3 [&_:is(h1,h2,h3,h4)]:font-semibold [&_:is(p,ul,ol,pre,h1,h2,h3,h4)]:mb-2 [&_:is(ul,ol)]:pl-5 [&_code]:rounded [&_code]:bg-foreground/7 [&_code]:px-1 [&_code]:py-px [&_code]:text-[0.9em] [&_li]:mb-1 [&_ol]:list-decimal [&_pre]:overflow-x-auto [&_ul]:list-disc [&>:first-child]:mt-0 [&>:last-child]:mb-0">
        {props.text ? (
          <MarkdownView text={props.text} link={link} gfm />
        ) : (
          <Muted>{props.none}</Muted>
        )}
      </div>
      {props.footer && <footer className="mt-1 border-t pt-3.5">{props.footer}</footer>}
    </article>
  );
}
