import type { PrChecks } from '@mesa/core';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { CheckRow } from './CheckRow';
import type { SendToAgent } from './useSendToAgent';

/** A pull request's checks: what fails, then what runs, and the rest folded under its count. */
export function CheckList(props: {
  read: Pick<PrChecks, 'project' | 'provider' | 'checks'>;
  /** The session's agent, which reads a check's log and fixes it; with none a log is on its page. */
  agent?: SendToAgent;
}) {
  const { project, provider, checks } = props.read;
  const of = (...states: string[]) => checks.filter(({ state }) => states.includes(state));
  const rows = (list: typeof checks) => (
    <ul>
      {list.map((check) => (
        <CheckRow
          // By what it is, not its place: one that ends moves the rest, and an open log stays open.
          key={`${check.name} ${check.log} ${check.url}`}
          check={check}
          project={project}
          provider={provider}
          agent={props.agent}
        />
      ))}
    </ul>
  );
  if (!checks.length)
    return <Muted className="px-3 pb-3 text-xs">No checks on its last commit.</Muted>;
  const passed = of('passing');
  const skipped = of('skipped');
  return (
    <section aria-label="Checks" className="grid grid-cols-[minmax(0,1fr)] gap-1 pb-3">
      {rows(of('failing', 'pending'))}
      {passed.length > 0 && (
        <FoldGroup
          name={`${passed.length} passed`}
          folded={passed.length < checks.length}
          className="px-3 [&>div:last-child:not(:first-child)]:-mx-3"
        >
          {rows(passed)}
        </FoldGroup>
      )}
      {skipped.length > 0 && (
        <FoldGroup
          name={`${skipped.length} skipped`}
          folded
          className="px-3 [&>div:last-child:not(:first-child)]:-mx-3"
        >
          {rows(skipped)}
        </FoldGroup>
      )}
    </section>
  );
}
