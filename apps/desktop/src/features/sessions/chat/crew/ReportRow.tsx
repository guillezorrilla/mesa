import type { ChildReport, SessionState } from '@mesa/core';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { FoldedText } from '@/components/text/FoldedText';
import { cn } from '@/lib/utils';
import { WorkerQuestionField } from '../../crew/questions/WorkerQuestionField';
import { StateIcon } from '../../state/StateIcon';
import { stateTone } from '../../state/stateTone';
import { useCrewChat } from './CrewChat';

/** Each kind's icon and colour, as the session state it reads like, and its words. */
const KINDS: Record<ChildReport['kind'], { state: SessionState; words: string }> = {
  done: { state: 'done', words: 'done' },
  failed: { state: 'failed', words: 'failed' },
  blocked: { state: 'waiting-question', words: 'blocked' },
  question: { state: 'waiting-question', words: 'asks you' },
  waiting: { state: 'waiting-permission', words: 'waits on a person' },
  ended: { state: 'stopped', words: 'ended' },
  finished: { state: 'idle', words: 'finished its turn' },
  gate: { state: 'done', words: 'gate resolved' },
};

/**
 * One report on a ReportCard: its worker and kind, folded to its first line until opened; open,
 * its text, and a question's reply field while the question is still open.
 */
export function ReportRow(props: { report: ChildReport; open: boolean; onToggle: () => void }) {
  const { report } = props;
  const crew = useCrewChat();
  const [all, setAll] = useState(false);
  const kind = KINDS[report.kind];
  const title =
    crew?.cards.find((card) => card.worker?.id === report.child)?.title ??
    report.childName ??
    (report.kind === 'gate' ? 'A person chose' : report.child);
  // Asked and still open: the crew's open questions say so (an answered one leaves them).
  const asks =
    report.question &&
    (!crew?.asked.data || crew.questions.some((question) => question.id === report.question));
  const Chevron = props.open ? ChevronDown : ChevronRight;
  return (
    <li data-testid="report-row" data-kind={report.kind} className="grid gap-2 px-3 py-2">
      <button
        type="button"
        aria-expanded={props.open}
        className="flex min-w-0 items-start gap-2.5 text-left"
        onClick={props.onToggle}
      >
        <StateIcon state={kind.state} className="mt-0.5 size-4" />
        <span className="grid min-w-0 flex-1 gap-0.5">
          <span className="flex min-w-0 items-baseline gap-2 text-xs">
            <span className="truncate text-muted-foreground" title={title}>
              {title}
            </span>
            <span className={cn('shrink-0', stateTone(kind.state).ink)}>{kind.words}</span>
          </span>
          {!props.open && report.text && (
            <span className="line-clamp-2 text-sm">{report.text.split('\n')[0]}</span>
          )}
        </span>
        <Chevron aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      </button>
      {props.open && (
        <div className="ml-6.5 grid gap-2 text-sm">
          <FoldedText text={report.text} all={all} onAll={setAll} testId="report-text" />
          {report.question &&
            (asks ? (
              <WorkerQuestionField
                question={report.question}
                label={`Answer ${title}`}
                onAnswered={() => report.question && crew?.answered(report.question)}
              />
            ) : (
              <span className="text-muted-foreground text-xs">Answered</span>
            ))}
        </div>
      )}
    </li>
  );
}
