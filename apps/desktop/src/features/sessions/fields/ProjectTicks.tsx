import { lowerFirst } from '@mesa/core/browser';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';

/** Picks several of `projects`, with a search over them. */
export function ProjectTicks(props: {
  id: string;
  /** What the picked ones are for. */
  label: string;
  projects: readonly string[];
  chosen: readonly string[];
  /** In the order of `projects`. */
  onChange: (chosen: string[]) => void;
}) {
  const { id, label, projects, chosen } = props;
  const [filter, setFilter] = useState('');
  const visible = projects.filter((name) =>
    name.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  const tick = (name: string, on: boolean) =>
    props.onChange(projects.filter((each) => (each === name ? on : chosen.includes(each))));
  return (
    <div className="w-full rounded-md border">
      <div className="flex items-center gap-3 border-b p-2">
        <FilterField
          label={`Search ${lowerFirst(label)}`}
          placeholder="Search projects"
          value={filter}
          onChange={setFilter}
        />
        <Muted role="status" size="xs" className="shrink-0 pr-1 tabular-nums">
          {chosen.length} selected
        </Muted>
      </div>
      <ul aria-label={label} className="max-h-48 overflow-y-auto overscroll-contain p-1">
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
  );
}
