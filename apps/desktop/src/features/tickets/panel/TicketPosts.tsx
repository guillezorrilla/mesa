import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { TicketPost } from './TicketPost';
import type { useTicketDetail } from './useTicketDetail';

/** What is written on a ticket: its description, with `fields` at its foot, then its comments. */
export function TicketPosts(props: {
  read: ReturnType<typeof useTicketDetail>;
  fields?: ReactNode;
}) {
  const { full, failed } = props.read;
  if (!full)
    return (
      <>
        <Muted role="status">{failed ?? 'Reading the ticket...'}</Muted>
        {props.fields}
      </>
    );
  return (
    <>
      <section aria-label="Description">
        <TicketPost
          author={full.reporter}
          did="opened this"
          at={full.created}
          text={full.description}
          none="No description."
          footer={props.fields}
        />
      </section>
      <section aria-label="Comments" className="grid gap-3">
        <h3 className="font-medium text-muted-foreground text-xs">
          Comments {full.comments.length > 0 && <span>{full.comments.length}</span>}
        </h3>
        {full.comments.length ? (
          full.comments.map((comment, at) => (
            <TicketPost
              // biome-ignore lint/suspicious/noArrayIndexKey: comments never reorder; two can share an author and time.
              key={at}
              author={comment.author}
              did="commented"
              at={comment.created}
              text={comment.markdown}
              none="No text Mesa can show."
            />
          ))
        ) : (
          <Muted>No comments yet.</Muted>
        )}
      </section>
    </>
  );
}
