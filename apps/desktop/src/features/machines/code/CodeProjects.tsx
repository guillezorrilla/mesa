import type { CodeAccount, CodeHost } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { whyOf } from './codeWords';
import { ProjectAccount } from './ProjectAccount';

/** The projects at one host: the ones that work or wait in a line, or each with its account, and each other one with why. */
export function CodeProjects(props: {
  host: CodeHost;
  machine: string;
  /** Where there is more than one. */
  accounts?: CodeAccount[] | undefined;
  onChoose?: (project: string, account: string) => Promise<string | undefined>;
  /** Signs in to another account, for a project none here can read. */
  onAdd?: (() => void) | undefined;
}) {
  const { host, machine, accounts, onChoose, onAdd } = props;
  const named = (list: CodeHost['projects']) => list.map(({ name }) => name).join(', ');
  const chosen = host.projects.filter(
    (each) => accounts && onChoose && (each.why === 'choose' || (each.ok && each.account)),
  );
  const rest = host.projects.filter((each) => !chosen.includes(each));
  const works = rest.filter(({ ok }) => ok);
  const waits = rest.filter(({ why }) => why === 'not-signed-in' || why === 'ended');
  const others = rest.filter((each) => !each.ok && !waits.includes(each));
  return (
    <div className="space-y-1.5">
      {accounts &&
        onChoose &&
        chosen.map((each) => (
          <ProjectAccount key={each.name} project={each} accounts={accounts} onChoose={onChoose} />
        ))}
      {works.length > 0 && (
        <Muted size="xs" className="break-words">
          Git can read {named(works)}
        </Muted>
      )}
      {waits.length > 0 && (
        <Muted size="xs" className="break-words">
          Needed for {named(waits)}
        </Muted>
      )}
      {others.map((each) => (
        <div key={each.name} className="flex items-center justify-between gap-3 text-xs">
          <div className="min-w-0">
            <p className="break-words">{each.name}</p>
            <Muted size="xs" className="break-words">
              {whyOf(each, host.name, machine, Boolean(accounts))}
            </Muted>
          </div>
          {each.why === 'no-access' && onAdd && (
            <Button
              size="sm"
              variant="outline"
              className="shrink-0"
              aria-label={`Add another account for ${each.name}`}
              onClick={onAdd}
            >
              Add another account
            </Button>
          )}
        </div>
      ))}
    </div>
  );
}
