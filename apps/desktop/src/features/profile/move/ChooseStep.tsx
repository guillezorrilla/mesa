import type { MovePlan, ProfileRow, ProjectRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { PickList } from './PickList';
import { type MoveDraft, UNCHOSEN } from './useMoveDraft';
import { VaultChoice } from './VaultChoice';

/** More than this many projects get a field to find one. */
const FEW = 10;

/** Which projects go, to which profile, and the vault of one that has none of its own. */
export function ChooseStep(props: {
  projects: readonly ProjectRow[];
  profiles: readonly ProfileRow[];
  draft: MoveDraft;
  plan: MovePlan | undefined;
}) {
  const { projects, draft, plan } = props;
  const [find, setFind] = useState('');
  const wanted = find.trim().toLowerCase();
  const shown = projects.filter((project) => project.label.toLowerCase().includes(wanted));
  return (
    <>
      <div className="space-y-2">
        {projects.length > FEW && (
          <Input
            type="search"
            aria-label="Find a project"
            placeholder="Find a project"
            value={find}
            onChange={(event) => setFind(event.target.value)}
            onKeyDown={(event) => {
              // Enter would go on to the next step.
              if (event.key === 'Enter') event.preventDefault();
              if (event.key === 'Escape') setFind('');
            }}
          />
        )}
        {shown.length > 0 ? (
          <PickList
            id="move-project"
            label="Projects"
            all={wanted ? `Select these ${shown.length}` : 'Select all'}
            items={shown.map(({ name, label, path }) => ({ key: name, title: label, hint: path }))}
            picked={draft.projects}
            onPick={draft.setProjects}
          />
        ) : (
          <Muted>{wanted ? 'No project has that name.' : 'This profile has no projects.'}</Muted>
        )}
        {wanted && draft.projects.length > 0 && (
          <Muted size="xs" role="status">
            {counted(draft.projects.length, 'project')} ticked in all.
          </Muted>
        )}
      </div>
      <div className="space-y-2">
        <Label htmlFor="move-to">To profile</Label>
        <NativeSelect
          id="move-to"
          value={draft.existing}
          onChange={(event) => draft.setExisting(event.target.value)}
        >
          {draft.existing === UNCHOSEN && (
            <option value={UNCHOSEN} disabled>
              Choose a profile
            </option>
          )}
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
        <VaultChoice key={draft.to} plan={plan} draft={draft} />
      )}
    </>
  );
}
