import type { PrDetail } from '@mesa/core';
import { AgoTime } from '@/components/figures/AgoTime';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { Badge } from '@/components/ui/badge';
import { VERDICT_SAID } from '../../verdictWords';
import { Entry } from './Entry';
import { NewTag } from './NewTag';
import { SaidText } from './SaidText';

/** One comment: who, whether they are the pull request's author, their verdict, when, and its words. */
export function SaidComment(props: {
  pr: Pick<PrDetail, 'author'>;
  comment: PrDetail['conversation'][number];
  /** I have not seen it. */
  isNew?: boolean;
}) {
  const { author, mine, at, body, verdict } = props.comment;
  return (
    <Entry
      face={<PersonAvatar name={author} me={mine} size="lg" />}
      head={
        <>
          <span className="min-w-0 truncate font-semibold">{mine ? 'You' : author}</span>
          {author === props.pr.author && (
            <Badge variant="outline" className="font-normal text-muted-foreground">
              Author
            </Badge>
          )}
          {verdict && (
            <span className={VERDICT_SAID[verdict].tone}>{VERDICT_SAID[verdict].text}</span>
          )}
          <AgoTime at={at} />
          {props.isNew && <NewTag />}
        </>
      }
    >
      <SaidText text={body} />
    </Entry>
  );
}
