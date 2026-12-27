import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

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
  const [filter, setFilter] = useState('');
  const visible = projects.filter((name) =>
    name.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  const pick = (next: string) => {
    setFilter('');
    onChange(next === 'chosen' ? (project ?? null) : next);
  };
  const tick = (name: string, on: boolean) =>
    onChange(
      projects.filter((each) => (each === name ? on : chosen.includes(each))).join(',') || null,
    );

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
          <div className="rounded-md border">
            <div className="flex items-center gap-3 border-b p-2">
              <FilterField
                label="Search projects to advise"
                placeholder="Search projects"
                value={filter}
                onChange={setFilter}
              />
              <Muted role="status" size="xs" className="shrink-0 pr-1 tabular-nums">
                {chosen.length} selected
              </Muted>
            </div>
            <ul
              aria-label="Projects to advise"
              className="max-h-48 overflow-y-auto overscroll-contain p-1"
            >
              {visible.map((name) => (
                <li
                  key={name}
                  className="flex min-h-10 items-center gap-3 rounded-sm px-3 text-sm has-[[aria-checked=true]]:bg-picked hover:bg-accent active:bg-picked"
                >
                  <Checkbox
                    id={`${id}-${name}`}
                    checked={chosen.includes(name)}
                    onCheckedChange={(on) => tick(name, on === true)}
                  />
                  <label
                    className="min-w-0 flex-1 cursor-pointer py-2.5 [overflow-wrap:anywhere]"
                    htmlFor={`${id}-${name}`}
                  >
                    {name}
                  </label>
                </li>
              ))}
              {!visible.length && (
                <li className="p-3 text-sm text-muted-foreground">
                  No matching projects. Try another name.
                </li>
              )}
            </ul>
          </div>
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
