import { doingNow } from '@mesa/core/browser';
import { type CrewCard, coordinatorWords } from '../crewPlan';
import { TaskCriteria } from './TaskCriteria';

/**
 * What a Crew card says under its heading: that a follow-up is its first task's worker; what its worker is doing now, or its newest report
 * once done, and that it waits for the other workers; who it reports to when that is not its first
 * parent; its report's details file; and what else it waits for, by task title.
 */
export function CrewCardNotes(props: { card: CrewCard }) {
  const { card } = props;
  const worker = card.worker;
  const doing = worker && doingNow(worker);
  const report = worker?.report;
  const coordinator = coordinatorWords(worker);
  const also = card.phase === 'needs-you' && card.waitsFor.length > 0;
  return (
    <>
      {card.task?.follows && worker && (
        <p data-testid="crew-card-follows" className="ml-6.5 text-xs text-muted-foreground">
          Follow-up, same worker and branch
        </p>
      )}
      {card.phase === 'working' && doing ? (
        <p className="ml-6.5 truncate font-mono text-xs text-state-working" title={doing}>
          Now: {doing}
        </p>
      ) : report ? (
        <p className="ml-6.5 line-clamp-2 whitespace-pre-line text-xs" title={report.message}>
          {report.message}
        </p>
      ) : (
        doing && <p className="ml-6.5 truncate text-xs text-muted-foreground">{doing}</p>
      )}
      {card.task?.criteria && <TaskCriteria rows={card.task.criteria} />}
      {card.held && (
        <p data-testid="crew-card-held" className="ml-6.5 text-xs text-muted-foreground">
          Its report waits for the other workers, 2 minutes at most
        </p>
      )}
      {coordinator && (
        <p
          data-testid="crew-card-coordinator"
          className="ml-6.5 truncate text-xs text-muted-foreground"
        >
          {coordinator}
        </p>
      )}
      {report?.details && (
        <p
          data-testid="crew-report-details"
          className="ml-6.5 truncate font-mono text-[11px] text-muted-foreground"
          title={report.details}
        >
          details: {report.details}
        </p>
      )}
      {(also || (!worker && card.phase !== 'done')) && (
        <p data-testid="crew-card-waits" className="ml-6.5 text-xs text-muted-foreground">
          {also && `Also waits for ${card.waitsFor.join(', ')}.`}
          {also && !worker && ' '}
          {!worker && 'No worker yet.'}
        </p>
      )}
    </>
  );
}
