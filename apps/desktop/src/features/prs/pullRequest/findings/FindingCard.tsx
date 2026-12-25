import type { PrDetail, PrDraft } from '@mesa/core';
import { Bot } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { lineLabel } from '@/features/git/diff/notes/lineLabel';
import { cn } from '@/lib/utils';
import type { Finding } from '../drafts';
import { shortPlace } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { EditField } from '../writing/EditField';
import { editId, type PrWriting } from '../writing/usePrWriting';

/** Why a held one is on no line, when the branch moved under it. */
const movedWords = ({ from, line, side }: Finding) =>
  line === null
    ? 'The branch changed since.'
    : `The branch changed since, so ${lineLabel(from ?? line, line, side ?? 'new').toLowerCase()} may be other code now.`;

/** What the agent found: how sure it is, its words, and the three ways to decide on it. */
export function FindingCard(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'editDraft' | 'keep' | 'keeping'>;
  writing: PrWriting;
  finding: Finding;
  /** Who found it. */
  who: string;
  /** The one last gone to. */
  selected?: boolean;
  /** On its own, rather than in the card of the thread it answers. */
  card?: boolean;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { finding, acts, writing } = props;
  const { score } = finding.finding;
  const id = editId(finding.id);
  if (writing.isOpen(id)) return <EditField {...props} draft={finding} />;
  return (
    <article
      aria-label={`Finding, ${shortPlace(finding)}`}
      aria-current={props.selected || undefined}
      className={cn(
        'font-sans',
        props.card &&
          'my-1.5 max-w-3xl rounded-md border border-primary/40 bg-primary/5 px-3 py-2.5',
        props.card && props.selected && 'border-ring',
      )}
    >
      <div className="flex flex-wrap items-center gap-x-2">
        <Bot aria-hidden className="size-4 shrink-0 text-primary" />
        {props.placed && (
          <span className="min-w-0 truncate font-mono text-muted-foreground text-xs">
            {shortPlace(finding)}
          </span>
        )}
        <span className="font-medium text-[13px] first-letter:uppercase">
          {props.who} found this
        </span>
        {score !== null && (
          <span className="ml-auto text-muted-foreground text-xs tabular-nums">
            sure {score} of 10
          </span>
        )}
      </div>
      <p className="mt-1 whitespace-pre-wrap break-words text-sm leading-relaxed">{finding.body}</p>
      {finding.held && (
        <p className="mt-1 text-muted-foreground text-xs">
          Not sent with your last review, so it is only in Mesa.{' '}
          {finding.outdated && movedWords(finding)}
        </p>
      )}
      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        <Button size="xs" disabled={acts.keeping} onClick={() => void acts.keep([finding])}>
          Keep as my comment
        </Button>
        <Button
          size="xs"
          variant="outline"
          disabled={acts.keeping}
          onClick={() => writing.open(id)}
        >
          Edit
        </Button>
        <Button
          size="xs"
          variant="ghost"
          className="text-muted-foreground"
          disabled={acts.keeping}
          onClick={() => props.onDiscard(finding)}
        >
          Discard
        </Button>
      </div>
    </article>
  );
}
