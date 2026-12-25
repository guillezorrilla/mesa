import type { PrDetail } from '@mesa/core';
import { AgoTime } from '@/components/figures/AgoTime';
import { PersonAvatar } from '@/components/figures/PersonAvatar';

/** One comment: who, when, and its text as written (a provider's text is shown plain). */
export function CommentText(props: {
  comment: PrDetail['conversation'][number];
  /** Said in place of the author's name. */
  who?: string;
}) {
  const { author, at, body } = props.comment;
  return (
    <div className="flex gap-2.5">
      <PersonAvatar name={author} className="mt-0.5" />
      <div className="min-w-0 flex-1">
        <p className="flex items-baseline gap-2">
          <span className="truncate font-medium text-[13px]">{props.who ?? author}</span>
          <AgoTime at={at} />
        </p>
        <p className="mt-0.5 whitespace-pre-wrap break-words text-sm leading-relaxed">{body}</p>
      </div>
    </div>
  );
}
