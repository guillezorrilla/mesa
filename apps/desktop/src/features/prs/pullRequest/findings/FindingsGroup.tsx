import type { PrDetail, PrDraft } from '@mesa/core';
import { Bot } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { type Finding, threadOf, writerOf } from '../drafts';
import type { PrNotes } from '../prNotes';
import { CommentRow } from '../side/CommentRow';
import type { PrActs } from '../usePrActs';

/** The findings in the column, to decide on without going to each, or all at once. */
export function FindingsGroup(props: {
  pr: PrDetail;
  findings: readonly Finding[];
  /** The project's agent, for one that does not say who it is from. */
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
  // One whose lines may be other code now is kept by itself, once looked at.
  const sure = findings.filter(({ outdated }) => !outdated);
  const writers = [...new Set(findings.map((finding) => writerOf(finding, props.who)))];
  return (
    <FoldGroup
      name={`From ${writers.join(' and ')}, for you to decide`}
      count={findings.length}
      action={
        sure.length > 0 && (
          <Button
            variant="ghost"
            size="xs"
            className="text-primary"
            disabled={acts.keeping}
            onClick={() => acts.keep(sure)}
          >
            Keep all
          </Button>
        )
      }
    >
      <ul>
        {findings.map((finding) => {
          // Nothing else shows this one, so here is where it is decided on.
          if (!threadOf(props.pr, finding) && !props.canGoTo(finding))
            return <li key={finding.id}>{notes.findingCard(finding, true)}</li>;
          return (
            <li key={finding.id}>
              <CommentRow
                place={finding}
                face={<PersonAvatar icon={Bot} size="md" />}
                who={writerOf(finding, props.who)}
                body={finding.body}
                state={
                  finding.outdated && (
                    <span className="text-muted-foreground">
                      The branch changed since, so look at its lines first
                    </span>
                  )
                }
                selected={props.selected === finding.id}
                onGo={() => props.onGo(finding)}
              >
                <Button
                  size="sm"
                  variant="outline"
                  disabled={acts.keeping}
                  onClick={() => acts.keep([finding])}
                >
                  Keep
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-muted-foreground"
                  disabled={acts.keeping}
                  onClick={() => props.onDiscard(finding)}
                >
                  Discard
                </Button>
              </CommentRow>
            </li>
          );
        })}
      </ul>
    </FoldGroup>
  );
}
