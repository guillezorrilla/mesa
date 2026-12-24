import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { CompanySkillPanel } from '@/features/library/skill/CompanySkillPanel';
import { CompanySkillsPanel } from '@/features/library/skill/CompanySkillsPanel';
import { useCommand } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { InstalledSkillPanel } from './InstalledSkillPanel';
import { SkillCard } from './SkillCard';
import { inTab, SKILL_TABS, type SkillTab, skillCards } from './skillScopes';
import { useSkillPolicy } from './useSkillPolicy';

/** Installed skills are browsed here, one page per skill; their invocation stays in the terminal. */
export function SkillsPanel(props: {
  project: string;
  onDirtyChange: (dirty: boolean) => void;
  onAgentSettings: () => void;
}) {
  const skills = useCommand('skills.list', { project: props.project });
  const policy = useSkillPolicy(props.project, skills.refresh);
  const status = useCommand('library.status');
  const library = status.data?.joined ? status.data : undefined;
  const refreshLibrary = () => Promise.all([status.refresh(), skills.refresh()]);
  const [tab, setTab] = useState<SkillTab>('all');
  const [picked, setPicked] = useState<string>();
  const cards = skillCards(skills.data ?? []);
  // The open skill as the latest list has it, so a toggle or save shows on its page.
  const selected = cards.find((card) => card.id === picked);
  if (selected?.source === 'company' && library)
    return (
      <section data-testid="skills-workspace">
        <CompanySkillPanel
          library={library}
          project={props.project}
          row={selected}
          onBack={() => setPicked(undefined)}
          onChanged={refreshLibrary}
          onDirtyChange={props.onDirtyChange}
        />
      </section>
    );
  if (selected)
    return (
      <InstalledSkillPanel
        project={props.project}
        row={selected}
        policy={policy}
        onBack={() => setPicked(undefined)}
        onSaved={skills.refresh}
        onDirtyChange={props.onDirtyChange}
      />
    );
  const visible = inTab(cards, tab);
  return (
    <section data-testid="skills-workspace" className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <fieldset className="flex flex-wrap gap-1">
          <legend className="sr-only">Skill scope</legend>
          {SKILL_TABS.filter(
            (name) =>
              name === 'all' ||
              (name === 'company' ? library !== undefined : inTab(cards, name).length > 0),
          ).map((name) => (
            <button
              key={name}
              type="button"
              aria-pressed={tab === name}
              className={cn(
                'rounded-full px-3 py-1 text-sm capitalize text-muted-foreground hover:text-foreground',
                'aria-pressed:bg-accent aria-pressed:text-foreground',
              )}
              onClick={() => setTab(name)}
            >
              {name === 'company' ? library?.name : name} ({inTab(cards, name).length})
            </button>
          ))}
        </fieldset>
        <span className="ml-auto flex gap-2">
          <Button size="sm" variant="ghost" onClick={props.onAgentSettings}>
            Coding agents
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={policy.acting}
            onClick={() => void policy.sync()}
          >
            <RefreshCw aria-hidden className="size-4" /> Sync
          </Button>
        </span>
      </div>
      {tab === 'company' && library ? (
        <CompanySkillsPanel
          library={library}
          rows={visible}
          onOpen={setPicked}
          onChanged={refreshLibrary}
        />
      ) : (
        <>
          <Muted size="xs">
            Invoke an enabled skill from the session terminal with your agent's command.
          </Muted>
          <div className="grid gap-3 md:grid-cols-2">
            {visible.map((row) => (
              <SkillCard key={row.id} row={row} onOpen={() => setPicked(row.id)} />
            ))}
          </div>
          {visible.length === 0 && <Muted>No skills found.</Muted>}
        </>
      )}
    </section>
  );
}
