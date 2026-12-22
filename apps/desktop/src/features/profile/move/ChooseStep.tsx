import type { MovePlan, ProfileRow, ProjectRow } from '@mesa/core';
import { Muted } from '@/components/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import type { MoveDraft } from './useMoveDraft';
import { VaultChoice } from './VaultChoice';

/** Which projects go, to which profile, and the vault of one that has none of its own. */
export function ChooseStep(props: {
  projects: readonly ProjectRow[];
  profiles: readonly ProfileRow[];
  draft: MoveDraft;
  plan: MovePlan | undefined;
}) {
  const { projects, draft, plan } = props;
  const all = draft.projects.length === projects.length;
  return (
    <>
      <fieldset className="space-y-2">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5 pl-3">
            <Checkbox
              id="move-all"
              checked={all || (draft.projects.length > 0 && 'indeterminate')}
              onCheckedChange={() => draft.setProjects(all ? [] : projects.map((p) => p.name))}
            />
            <Label htmlFor="move-all">Select all</Label>
          </div>
          <Muted size="xs" className="tabular-nums">
            {draft.projects.length} of {projects.length}
          </Muted>
        </div>
        <ul
          aria-label="Projects"
          className="max-h-52 divide-y overflow-y-auto rounded-md border bg-card"
        >
          {projects.map((project) => (
            <li key={project.name} className="flex items-center gap-2.5 pl-3 hover:bg-accent/50">
              <Checkbox
                id={`move-project-${project.name}`}
                checked={draft.projects.includes(project.name)}
                onCheckedChange={() => draft.toggle(project.name)}
              />
              <Label
                htmlFor={`move-project-${project.name}`}
                className="block min-w-0 flex-1 truncate py-2.5 pr-3 font-normal"
                title={project.path}
              >
                {project.label}
              </Label>
            </li>
          ))}
        </ul>
      </fieldset>
      <div className="space-y-2">
        <Label htmlFor="move-to">To the profile</Label>
        <NativeSelect
          id="move-to"
          value={draft.existing}
          onChange={(event) => draft.setExisting(event.target.value)}
        >
          {props.profiles.map((profile) => (
            <option key={profile.name} value={profile.name}>
              {profile.name}
            </option>
          ))}
          <option value="">New profile...</option>
        </NativeSelect>
        {!draft.existing && (
          <>
            <Input
              id="move-new-profile"
              aria-label="Name of the new profile"
              placeholder="Client work"
              maxLength={64}
              value={draft.label}
              aria-invalid={Boolean(draft.problem)}
              onChange={(event) => draft.setLabel(event.target.value)}
            />
            <Muted size="xs" role={draft.problem ? 'alert' : undefined}>
              {draft.problem ?? (draft.to ? `Saved as ${draft.to}` : 'Give it a name.')}
            </Muted>
          </>
        )}
      </div>
      {plan?.to.vaultFor && plan.to.profile === draft.to && !draft.problem && (
        <VaultChoice
          plan={plan}
          vault={draft.vault}
          problem={draft.vaultProblem}
          onVault={draft.setVault}
          whole={draft.whole}
          onWhole={draft.setWhole}
        />
      )}
    </>
  );
}
