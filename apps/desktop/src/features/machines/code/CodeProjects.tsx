import type { CodeHost } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { whyOf } from './codeWords';

/** The projects at one host: the ones that work or wait in a line, and each other one with why. */
export function CodeProjects({ host, machine }: { host: CodeHost; machine: string }) {
  const named = (list: CodeHost['projects']) => list.map(({ name }) => name).join(', ');
  const works = host.projects.filter(({ ok }) => ok);
  const waits = host.projects.filter(({ why }) => why === 'not-signed-in' || why === 'ended');
  const others = host.projects.filter((each) => !each.ok && !waits.includes(each));
  return (
    <div className="space-y-1.5">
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
        <div key={each.name} className="text-xs">
          <p className="break-words">{each.name}</p>
          <Muted size="xs" className="break-words">
            {whyOf(each, host.name, machine)}
          </Muted>
        </div>
      ))}
    </div>
  );
}
