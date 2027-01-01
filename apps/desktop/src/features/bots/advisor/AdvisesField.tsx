import type { Bot } from '@mesa/core';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { ProjectTicks } from '@/features/sessions/fields/ProjectTicks';

/** null is an unfinished selection. The empty string explicitly leaves assignment to projects. */
export function AdvisesField(props: {
  id: string;
  mode?: Bot['advisorMode'];
  value: string | null;
  project?: string;
  projects: readonly string[];
  onChange: (value: string | null) => void;
}) {
  const { value, project, projects, id, onChange } = props;
  const kind = value === 'this' || value === 'all' || value === '' ? value : 'chosen';
  const chosen = kind === 'chosen' && value ? value.split(',') : [];
  const pick = (next: string) => onChange(next === 'chosen' ? (project ?? null) : next);

  return (
    <section aria-label="Advises" className="w-full min-w-0 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <label htmlFor={id} className="font-semibold text-sm">
          Projects to advise
        </label>
        <div className="w-60 max-w-full">
          <NativeSelect id={id} value={kind} onChange={({ target }) => pick(target.value)}>
            {project && (
              <NativeSelectOption value="this">This project ({project})</NativeSelectOption>
            )}
            <NativeSelectOption value="chosen">Chosen projects</NativeSelectOption>
            <NativeSelectOption value="all">All projects</NativeSelectOption>
            <NativeSelectOption value="">Only when assigned</NativeSelectOption>
          </NativeSelect>
        </div>
      </div>
      {kind === 'chosen' &&
        (projects.length ? (
          <ProjectTicks
            id={id}
            label="Projects to advise"
            projects={projects}
            chosen={chosen}
            onChange={(next) => onChange(next.join(',') || null)}
          />
        ) : (
          <Muted>Add a project in Mesa or choose Only when assigned to start a chat.</Muted>
        ))}
      {kind === 'all' ? (
        <Notice tone="warning" title="This includes projects you add later.">
          {props.mode === 'questions'
            ? 'New sessions without another advisor will ask this bot for decisions.'
            : 'New sessions without another advisor will send their plans here. Claude Code waits for approval before editing files. Other agents are asked to wait.'}
        </Notice>
      ) : (
        <Muted size="xs">
          {kind === ''
            ? 'Assign this advisor in project settings or when starting a session.'
            : value === null && projects.length
              ? 'Select at least one project. Projects with their own advisor keep it.'
              : 'New sessions in these projects ask this advisor first. Projects with their own advisor keep it.'}
        </Muted>
      )}
    </section>
  );
}
