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
import { useNow } from '@/lib/time/useNow';
import { reviewSessionsOf, sessionsBehind } from '../../reviewSessions';
import { SessionFact } from '../../SessionFact';
import { progressWords, standing, whyAll } from '../standing';
import { ReviewRules } from './ReviewRules';

/** What the pull request is: its description, where it stands, and how it is reviewed. */
export function AboutPanel(props: {
  pr: PrDetail;
  since?: PrSince | null;
  sessions: readonly TreeRow[];
}) {
  const { pr } = props;
  const now = useNow();
  const [all, setAll] = useState(false);
  const whole = whyAll(props.since);
  const last = reviewSessionsOf(props.sessions, pr).all.at(-1);
  const behind = sessionsBehind(props.sessions, pr);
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
        {whole && <p>{whole}</p>}
        <CommentProgress pr={pr} />
        <FactList
          facts={[
            ['Branch', <Mono key="branch">{pr.branch}</Mono>],
            ['Into', <Mono key="base">{pr.base}</Mono>],
            ['Updated', relativeAgo(pr.updatedAt, now)],
            [
              'Session',
              behind.length > 0 && (
                <SessionFact key="session" sessions={behind} board={props.sessions} />
              ),
            ],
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
  const progress = threadProgress(pr);
  const words = progressWords(progress);
  if (!words) return null;
  return (
    <div className="grid gap-1.5 text-muted-foreground text-xs tabular-nums">
      <Progress value={(progress.done / progress.of) * 100} aria-label={words} className="h-1.5" />
      {words}
    </div>
  );
}
