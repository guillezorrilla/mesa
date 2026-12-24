import type { JoinedLibrary, SkillInventoryRow } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SkillCard } from '@/features/skills/SkillCard';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { LibraryAlerts } from '../LibraryAlerts';

/** The company's Skills in a project's Settings, the switched-off ones too. */
export function CompanySkillsPanel(props: {
  library: JoinedLibrary;
  rows: readonly SkillInventoryRow[];
  onOpen: (id: string) => void;
  onChanged: () => Promise<unknown>;
}) {
  const { library, rows } = props;
  const run = useRun();
  const { acting, act } = useAct();
  const off = rows.filter((row) => !row.enabled);
  return (
    <>
      <Muted size="xs">
        Everyone at {library.name} has these, in every project. New versions arrive by themselves.
      </Muted>
      <LibraryAlerts library={library} />
      <div className="grid gap-3 md:grid-cols-2">
        {rows
          .filter((row) => row.enabled)
          .map((row) => (
            <SkillCard key={row.id} row={row} onOpen={() => props.onOpen(row.id)} />
          ))}
        {off.map(({ name, description }) => (
          <div key={name} className="flex items-center gap-3 rounded-lg border border-dashed p-4">
            <div className="min-w-0 flex-1">
              <p className="truncate font-medium">{name}</p>
              <Muted size="xs" className="truncate">
                Off on this Mac. {description}
              </Muted>
            </div>
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() =>
                void act(async () => {
                  if (await run('library.skill', { name, enabled: true })) await props.onChanged();
                  return undefined;
                })
              }
            >
              Switch on
            </Button>
          </div>
        ))}
      </div>
      {rows.length === 0 && (
        <Muted>
          {library.name} shares no skills yet. A pull request on {library.host} adds the first.
        </Muted>
      )}
    </>
  );
}
