import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

/** Narrows a screen of every project to one of `names`; empty is all of them. */
export function ProjectFilterField(props: {
  id: string;
  /** The projects the screen has something of, in any order, repeats too. */
  names: readonly string[];
  value: string;
  onChange: (project: string) => void;
}) {
  const { value } = props;
  // The picked one stays listed when the screen has nothing of it.
  const names = [...new Set([...props.names, ...(value ? [value] : [])])].sort();
  return (
    <NativeSelect
      id={props.id}
      aria-label="Project"
      size="sm"
      className="bg-background dark:bg-background"
      value={value}
      onChange={(event) => props.onChange(event.target.value)}
    >
      <NativeSelectOption value="">All projects</NativeSelectOption>
      {names.map((name) => (
        <NativeSelectOption key={name} value={name}>
          {name}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  );
}
