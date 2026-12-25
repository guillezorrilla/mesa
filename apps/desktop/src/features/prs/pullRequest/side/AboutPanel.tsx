import type { PrDetail, PrSince, TreeRow } from '@mesa/core';
import {
  PROMPT_ONLY,
  promptGuarded,
  relativeAgo,
  reviewing,
  reviewLabel,
  threadProgress,
} from '@mesa/core/browser';
import { type ReactNode, useState } from 'react';
import { FactList } from '@/components/lists/FactList';
import { FoldedText } from '@/components/text/FoldedText';
import { Muted } from '@/components/text/Muted';
import { Progress } from '@/components/ui/progress';
import { useCommand } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { CheckList } from '../../checks/CheckList';
import { reviewSessionsOf } from '../../reviewSessions';
import { progressWords } from '../notices';
import { standing } from '../standing';

/** What the pull request is: its description, where it stands, its checks, and how it is reviewed. */
export function AboutPanel(props: {
  pr: PrDetail;
  since?: PrSince | null;
  sessions: readonly TreeRow[];
}) {
  const { pr } = props;
  const now = useNow();
  const [all, setAll] = useState(false);
  const last = reviewSessionsOf(props.sessions, pr).all.at(-1);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] divide-y text-[13px]">
      <Part name="Description">
        {pr.body.trim() ? (
          <FoldedText text={pr.body.trim()} all={all} onAll={setAll} />
        ) : (
          <Muted>{pr.author} wrote no description.</Muted>
        )}
      </Part>
      <Part name="Where it stands">
        <p>{standing(pr, now, props.since)}</p>
        <CommentProgress pr={pr} />
        <FactList
          facts={[
            ['Branch', <Mono key="branch">{pr.branch}</Mono>],
            ['Into', <Mono key="base">{pr.base}</Mono>],
            ['Updated', relativeAgo(pr.updatedAt, now)],
            [
              'Review',
              last?.review && (
                <span data-testid="review-label">
                  {reviewLabel(last.review)}
                  {reviewing(last) && ', running'}
                  {promptGuarded(last.agent, last.review) && `, ${PROMPT_ONLY}`}
                </span>
              ),
            ],
          ]}
        />
      </Part>
      <Part name="Checks">
        <div className="-mx-4 -mb-3">
          <CheckList read={{ project: pr.project, provider: pr.provider, checks: pr.checkList }} />
        </div>
      </Part>
      <Part name="How it is reviewed">
        <ReviewRules project={pr.project} />
      </Part>
    </div>
  );
}

function Part(props: { name: string; children: ReactNode }) {
  return (
    <section aria-label={props.name} className="grid grid-cols-[minmax(0,1fr)] gap-2 px-4 py-3">
      <h3 className="font-medium">{props.name}</h3>
      {props.children}
    </section>
  );
}

const Mono = (props: { children: string }) => (
  <span className="break-all font-mono text-xs">{props.children}</span>
);

/** How far the author got with my comments. */
function CommentProgress({ pr }: { pr: PrDetail }) {
  const words = progressWords(pr);
  const { done, of } = threadProgress(pr);
  if (!words) return null;
  return (
    <div className="grid gap-1.5 text-muted-foreground text-xs tabular-nums">
      <Progress value={(done / of) * 100} aria-label={words} className="h-1.5" />
      {words}
    </div>
  );
}

/** The score a finding needs to be written, and the voice comments are written in. */
function ReviewRules({ project }: { project: string }) {
  const defaults = useCommand('prs.defaults', { project });
  const voice = useCommand('prs.voice');
  const [all, setAll] = useState(false);
  return (
    <>
      {defaults.data && (
        <p>A finding is written only from a score of {defaults.data.bar} out of 10.</p>
      )}
      {voice.data &&
        (voice.data.text?.trim() ? (
          <>
            <p>Comments are written in your voice:</p>
            <div className="grid gap-1 text-muted-foreground">
              <FoldedText text={voice.data.text.trim()} all={all} onAll={setAll} />
            </div>
          </>
        ) : (
          <Muted className="break-words">
            No voice yet. Describe how you write in{' '}
            <code className="break-all font-mono text-xs">{voice.data.path}</code>
          </Muted>
        ))}
    </>
  );
}
