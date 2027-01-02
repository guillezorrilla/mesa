import type { HandedWork } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { FactList } from '@/components/lists/FactList';
import { Notice } from '@/components/status/Notice';
import { CutStartText } from '@/components/text/CutStartText';
import { Muted } from '@/components/text/Muted';

/** How many changed files are named before the rest is a number. */
const NAMED = 4;

/** What a bot gets with the work it is handed, and what becomes of the sessions that had it. */
export function HandedWorkFacts({ work }: { work: HandedWork }) {
  const busy = work.stops.filter((stop) => stop.asks);
  const idle = work.stops.filter((stop) => !stop.asks);
  const named = work.changes.slice(0, NAMED);
  const more = work.changed - named.length;
  const changes = work.changed > 0 && (
    <>
      {counted(work.changed, 'file')}, not committed
      {named.map((path) => (
        <CutStartText key={path} text={path} className="block text-muted-foreground" />
      ))}
      {more > 0 && (
        <Muted size="xs" className="block">
          and {more} more
        </Muted>
      )}
    </>
  );
  return (
    <div data-testid="handed-work" className="space-y-3 text-sm">
      <FactList
        wide
        facts={[
          ['Branch', work.branch ?? 'A new one, as the folder is on none'],
          ['Folder', <CutStartText key="folder" text={work.folder} className="block leading-5" />],
          ['Changes', changes || 'All committed'],
          ['Chat so far', work.conversation?.title ?? 'None'],
          ['Stops', idle.length > 0 && `${idle.map((stop) => stop.title).join(', ')}, idle now`],
        ]}
      />
      {busy.map((stop) => (
        <Notice key={stop.session} tone="warning" title={`${stop.title} is ${stop.doing}`}>
          Sending stops it there, as two agents never write in one folder. Its files and its chat
          stay.
        </Notice>
      ))}
    </div>
  );
}
