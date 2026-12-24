import { timeAgo } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';

/** Links in a ticket's text open in the browser, never in the app. */
const link = (href: string, children: ReactNode) => (
  <a className="text-primary underline" href={href} target="_blank" rel="noopener noreferrer">
    {children}
  </a>
);

/** What someone wrote on a ticket, its description or a comment: who and when, then the text. */
export function TicketPost(props: {
  author?: string | undefined;
  /** What the author did, such as commented. */
  did: string;
  /** When, ISO 8601. */
  at?: string | undefined;
  text: string;
  /** Under a line at its foot: the ticket's fields. */
  footer?: ReactNode;
}) {
  const { author, at } = props;
  return (
    <article className="grid gap-2.5 rounded-lg border bg-card px-4 py-3.5">
      {author && (
        <header className="flex min-w-0 items-center gap-2 text-xs">
          <PersonAvatar name={author} />
          <span className="truncate font-medium text-[13px]">{author}</span>
          <span className="shrink-0 text-muted-foreground">
            {props.did} {at && timeAgo(at, Date.now())}
          </span>
        </header>
      )}
      <div className="min-w-0 max-w-[72ch] break-words text-sm leading-relaxed [&_.task-list-item]:-ml-5 [&_.task-list-item]:list-none [&_:is(h1,h2,h3,h4)]:mt-3 [&_:is(h1,h2,h3,h4)]:font-semibold [&_:is(p,ul,ol,pre,h1,h2,h3,h4)]:mb-2 [&_:is(ul,ol)]:pl-5 [&_code]:rounded [&_code]:bg-foreground/7 [&_code]:px-1 [&_code]:py-px [&_code]:text-[0.9em] [&_input]:mr-2 [&_input]:align-[-2px] [&_input]:accent-primary [&_li]:mb-1 [&_ol]:list-decimal [&_pre]:overflow-x-auto [&_ul]:list-disc [&>:first-child]:mt-0 [&>:last-child]:mb-0">
        {props.text ? (
          <MarkdownView text={props.text} link={link} gfm />
        ) : (
          <Muted>No description.</Muted>
        )}
      </div>
      {props.footer && <footer className="mt-1 border-t pt-3.5">{props.footer}</footer>}
    </article>
  );
}
