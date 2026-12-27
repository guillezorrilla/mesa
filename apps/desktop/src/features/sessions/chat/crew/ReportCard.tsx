import type { ChildReport } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { YOU } from '../messages/ChatRow';
import { useRowChoice } from '../reading/reading';
import { CrewChatCard } from './CrewChatCard';
import { ReportRow } from './ReportRow';

/** Whether a report waits on the person or the coordinator: its row opens first. */
const needsYou = (report: ChildReport) =>
  report.kind === 'question' || report.kind === 'blocked' || report.kind === 'waiting';

/**
 * Child reports delivered to a coordinator in one prompt (#1350, design C): one digest card, a
 * row per report (ReportRow), the first that needs you opened. Show as sent gives the prompt as
 * typed.
 */
export function ReportCard(props: { id: string; reports: readonly ChildReport[]; text: string }) {
  const [raw, setRaw] = useRowChoice(`raw:${props.id}`, false);
  const first = props.reports.findIndex(needsYou);
  const [open, setOpen] = useRowChoice(`report:${props.id}`, first);
  const count = props.reports.length;
  return (
    <CrewChatCard
      label="News from your crew"
      testId="report-card"
      title={
        <>
          <span className="font-medium text-sm">News from your crew</span>
          <span className="text-muted-foreground text-xs">
            {count} {count === 1 ? 'report' : 'reports'}
          </span>
        </>
      }
      aside={
        <Button
          size="sm"
          variant="ghost"
          aria-pressed={raw}
          className="ml-auto h-7 text-xs"
          onClick={() => setRaw(!raw)}
        >
          {raw ? 'Show as card' : 'Show as sent'}
        </Button>
      }
    >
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
              onToggle={() => setOpen(open === index ? -1 : index)}
            />
          ))}
        </ul>
      )}
    </CrewChatCard>
  );
}
