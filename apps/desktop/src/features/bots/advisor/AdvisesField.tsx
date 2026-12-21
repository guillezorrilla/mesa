import { Checkbox } from '@/components/ui/checkbox';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

/** Which of Advises' choices `value` (`mesa bots set <name> advises`'s words) is. */
const kindOf = (value: string) =>
  value === 'this' || value === 'all' || value === '' ? value : 'chosen';

/**
 * Which projects an advisor advises by itself: its own (`this`), those ticked, or all, as the
 * words `mesa bots set <name> advises` takes. A project's own advisor still wins.
 */
export function AdvisesField(props: {
  id: string;
  value: string;
  /** Its own project; none for General. */
  project?: string;
  projects: readonly string[];
  onChange: (value: string) => void;
}) {
  const { value, project } = props;
  const kind = kindOf(value);
  const chosen = kind === 'chosen' ? value.split(',') : [];
  const pick = (next: string) =>
    props.onChange(next === 'chosen' ? (project ?? props.projects[0] ?? '') : next);
  const tick = (name: string, on: boolean) =>
    props.onChange(
      props.projects.filter((each) => (each === name ? on : chosen.includes(each))).join(','),
    );
  return (
    <div className="flex flex-col items-end gap-2">
      <div className="w-58">
        <NativeSelect id={props.id} value={kind} onChange={({ target }) => pick(target.value)}>
          <NativeSelectOption value="this" disabled={!project}>
            {project ? `This project, ${project}` : 'This project'}
          </NativeSelectOption>
          <NativeSelectOption value="chosen">Chosen projects</NativeSelectOption>
          <NativeSelectOption value="all">All projects</NativeSelectOption>
          <NativeSelectOption value="">Only where a project picks it</NativeSelectOption>
        </NativeSelect>
      </div>
      {kind === 'chosen' && (
        <ul aria-label="Projects it advises" className="space-y-1.5">
          {props.projects.map((name) => (
            <li key={name} className="flex items-center justify-end gap-2 text-sm">
              <label htmlFor={`${props.id}-${name}`}>{name}</label>
              <Checkbox
                id={`${props.id}-${name}`}
                checked={chosen.includes(name)}
                onCheckedChange={(on) => tick(name, on === true)}
              />
            </li>
          ))}
        </ul>
      )}
      {kind === 'all' && (
        <p role="status" className="text-state-waiting text-xs">
          Every session in every project waits for its plan check.
        </p>
      )}
    </div>
  );
}
