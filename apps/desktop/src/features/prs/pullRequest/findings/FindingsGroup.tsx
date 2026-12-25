import type { PrDraft } from '@mesa/core';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import type { Finding } from '../drafts';
import type { PrNotes } from '../prNotes';
import { CommentRow } from '../side/CommentRow';
import type { PrActs } from '../usePrActs';

/** The findings in the column, to decide on without going to each, or all at once. */
export function FindingsGroup(props: {
  findings: readonly Finding[];
  who: string;
  acts: Pick<PrActs, 'keep' | 'keeping'>;
  notes: PrNotes;
  /** The one last gone to. */
  selected?: string;
  /** Whether the diff has a place for it to go to. */
  canGoTo: (finding: Finding) => boolean;
  onGo: (finding: Finding) => void;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { findings, acts, notes } = props;
  return (
    <FoldGroup
      name={`From ${props.who}, for you to decide`}
      count={findings.length}
      action={
        <Button
          variant="ghost"
          size="xs"
          className="text-primary"
          disabled={acts.keeping}
          onClick={() => void acts.keep(findings)}
        >
          Keep all
        </Button>
      }
    >
      <ul>
        {findings.map((finding) => {
          // Nothing else shows this one, so here is where it is decided on.
          if (!notes.threadOf(finding) && !props.canGoTo(finding))
            return <li key={finding.id}>{notes.findingCard(finding, true)}</li>;
          return (
            <li key={finding.id} className="pb-1.5">
              <CommentRow
                place={finding}
                body={finding.body}
                selected={props.selected === finding.id}
                onGo={() => props.onGo(finding)}
              />
              <div className="flex gap-1.5 px-2.5">
                <Button
                  size="xs"
                  variant="outline"
                  disabled={acts.keeping}
                  onClick={() => void acts.keep([finding])}
                >
                  Keep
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
            </li>
          );
        })}
      </ul>
    </FoldGroup>
  );
}
