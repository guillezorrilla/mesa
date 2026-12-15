import type { ChildReport, SessionState } from '@mesa/core';
import { ChevronDown, ChevronRight, Users } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { StateIcon } from '../StateIcon';
import { WorkerQuestionField } from '../selected/WorkerQuestionField';
import { stateTone } from '../stateTone';
import { YOU } from './ChatRow';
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

/** Past six lines (line-clamp-6), or this many characters that wrap past them, a report's text folds until Show all. */
const FOLD_LINES = 6;
const FOLD_CHARS = 600;

/** Whether a report waits on the person or the coordinator: its row opens first. */
const needsYou = (report: ChildReport) =>
  report.kind === 'question' || report.kind === 'blocked' || report.kind === 'waiting';

/**
 * Child reports delivered to a coordinator in one prompt (#1350, design C): one digest card, a
 * row per report naming its worker and kind, the first that needs you opened; a question's row
 * has the reply field the Crew panel's questions use. Show as sent gives the prompt as typed.
 */
export function ReportCard(props: { reports: readonly ChildReport[]; text: string }) {
  const [raw, setRaw] = useState(false);
  const first = props.reports.findIndex(needsYou);
  const [open, setOpen] = useState<number | undefined>(first < 0 ? undefined : first);
  const count = props.reports.length;
  return (
    <li className="flex">
      <section
        aria-label="News from your crew"
        data-testid="report-card"
        className="w-full overflow-hidden rounded-lg border bg-card"
      >
        <header className="flex min-w-0 items-center gap-2 border-b px-3 py-2">
          <Users aria-hidden className="size-4 shrink-0 text-state-working" />
          <span className="font-medium text-sm">News from your crew</span>
          <span className="text-muted-foreground text-xs">
            {count} {count === 1 ? 'report' : 'reports'}
          </span>
          <Button
            size="sm"
            variant="ghost"
            aria-pressed={raw}
            className="ml-auto h-7 text-xs"
            onClick={() => setRaw((shown) => !shown)}
          >
            {raw ? 'Show as card' : 'Show as sent'}
          </Button>
        </header>
        {raw ? (
          <div className="p-3">
            <div className={cn(YOU, 'max-w-none text-[13px]')}>{props.text}</div>
          </div>
        ) : (
          <ul className="divide-y">
            {props.reports.map((report, index) => (
              <ReportRow
                // biome-ignore lint/suspicious/noArrayIndexKey: a delivered prompt never changes.
                key={index}
                report={report}
                open={open === index}
                onToggle={() => setOpen(open === index ? undefined : index)}
              />
            ))}
          </ul>
        )}
      </section>
    </li>
  );
}

function ReportRow(props: { report: ChildReport; open: boolean; onToggle: () => void }) {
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
  const long = report.text.split('\n').length > FOLD_LINES || report.text.length > FOLD_CHARS;
  const Chevron = props.open ? ChevronDown : ChevronRight;
  return (
    <li data-testid="report-row" data-kind={report.kind} className="grid gap-2 px-3 py-2">
      <button
        type="button"
        aria-expanded={props.open}
        className="flex min-w-0 items-center gap-2.5 text-left"
        onClick={props.onToggle}
      >
        <StateIcon state={kind.state} className="size-4" />
        <span className="shrink-0 font-medium text-sm">{title}</span>
        <span className={cn('truncate text-xs', stateTone(kind.state).ink)}>
          {kind.words}
          {!props.open && report.text && ` · ${report.text.split('\n')[0]}`}
        </span>
        <Chevron aria-hidden className="ml-auto size-4 shrink-0 text-muted-foreground" />
      </button>
      {props.open && (
        <div className="ml-6.5 grid gap-2 text-sm">
          {report.text && (
            <p
              data-testid="report-text"
              className={cn('whitespace-pre-wrap break-words', long && !all && 'line-clamp-6')}
            >
              {report.text}
            </p>
          )}
          {long && (
            <Button
              size="xs"
              variant="ghost"
              className="justify-self-start"
              onClick={() => setAll((shown) => !shown)}
            >
              {all ? 'Fold' : 'Show all'}
            </Button>
          )}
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
