import type { ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { Folder, MessageSquare } from 'lucide-react';
import { PickerField, type PickerRow } from '@/components/controls/PickerField';
import { recentPicks, rememberPick } from '@/lib/recentPicks';

const look = (name: string) =>
  name === GENERAL_PROJECT
    ? {
        icon: <MessageSquare aria-hidden className="size-3.5 text-muted-foreground" />,
        name: 'General',
      }
    : { icon: <Folder aria-hidden className="size-3.5 text-muted-foreground" />, name };

/**
 * Picks a registered project, for a new session or a skill run (General too with `general`); one
 * whose folder is gone is listed but cannot be picked, since nothing can start there.
 */
export function ProjectField({
  label = 'Project',
  projects,
  general,
  value,
  onChange,
  ...row
}: PickerRow & {
  label?: string;
  projects: readonly ProjectRow[] | undefined;
  /** General, first, for a session in no project. */
  general?: boolean;
  /** Its name, or `GENERAL_PROJECT`; empty while none is picked. */
  value: string;
  onChange: (project: string) => void;
}) {
  const items = [
    ...(general ? [{ value: GENERAL_PROJECT, ...look(GENERAL_PROJECT) }] : []),
    ...(projects ?? []).map(({ name, exists }) => ({
      value: name,
      ...look(name),
      disabled: !exists,
    })),
  ];
  return (
    <PickerField
      {...row}
      label={label}
      placeholder="Search projects"
      shown={value ? look(value) : { name: 'Choose a project' }}
      value={value}
      groups={[{ heading: 'All projects', items }]}
      recent={recentPicks('project')}
      onPick={(picked) => {
        rememberPick('project', picked);
        onChange(picked);
      }}
    />
  );
}
