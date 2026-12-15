/** The words Mesa's news prompt to a parent starts with (reports/delivery.rs `prompt`). */
const HEADER = '[mesa] News from your child sessions';
const FENCE = '```untrusted-agent-text';

/** What a Child report says it is, as the news prompt names it. */
export type ReportKind =
  | 'done'
  | 'failed'
  | 'blocked'
  | 'question'
  | 'waiting'
  | 'ended'
  | 'finished'
  | 'gate';

/** One Child report read back from a news prompt: who sent it, what kind, and its text. */
export type ChildReport = {
  kind: ReportKind;
  /** The worker's id and name; none for a gate a person resolved. */
  child?: string;
  name?: string;
  /** Its words: the report's message, the question, what the worker waits on, or how it ended. */
  text: string;
  /** A question's id, for its reply. */
  question?: string;
};

/** Whether a report waits on the person or the coordinator: its row opens first. */
export const needsYou = (report: ChildReport) =>
  report.kind === 'question' || report.kind === 'blocked' || report.kind === 'waiting';

const WHO =
  /^- (\S+) \((.*)\) (reported (done|failed|blocked)\b|asks you question (\S+):|ended \((\w+)\)\.|is waiting on a person to answer (.*?); only|finished its turn)/;

/**
 * The Child reports a news prompt carries (reports/delivery.rs `report_lines`), oldest first; none
 * for any other text. Each report's fenced words lose the prompt's two-space indent.
 */
export function childReports(text: string): ChildReport[] | undefined {
  const start = text.indexOf(HEADER);
  if (start < 0) return undefined;
  const lines = text.slice(start).split('\n');
  const reports: ChildReport[] = [];
  for (let at = 1; at < lines.length; at++) {
    const line = lines[at] ?? '';
    if (!line.startsWith('- ')) continue;
    // The fenced block that follows a header line, if one does.
    const fenced: string[] = [];
    if (lines[at + 1]?.trim() === FENCE) {
      let end = at + 2;
      while (end < lines.length && lines[end]?.trim() !== '```') end++;
      fenced.push(...lines.slice(at + 2, end).map((each) => each.replace(/^ {2}/, '')));
      at = end;
    }
    const words = fenced.join('\n');
    if (line.startsWith('- A person resolved gate ')) {
      reports.push({ kind: 'gate', text: words });
      continue;
    }
    const who = WHO.exec(line);
    if (!who) continue;
    const [, child, name, , reported, question, ended, waits] = who;
    const kind: ReportKind = reported
      ? (reported as ReportKind)
      : question
        ? 'question'
        : ended
          ? 'ended'
          : waits
            ? 'waiting'
            : 'finished';
    const said =
      kind === 'ended'
        ? `Ended (${ended})`
        : kind === 'waiting'
          ? `Waits on a person to answer ${waits}`
          : words;
    reports.push({ kind, child, name, text: said, ...(question ? { question } : {}) });
  }
  return reports.length ? reports : undefined;
}
