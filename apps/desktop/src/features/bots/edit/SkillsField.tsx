import { Plus, X } from 'lucide-react';
import { PickMenu } from '@/components/controls/PickMenu';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';

/** The Mesa skills a bot's sessions get besides their project's: one chip each, and Add. */
export function SkillsField(props: { skills: string[]; onChange: (skills: string[]) => void }) {
  const { skills, onChange } = props;
  const library = useCommand('skills.list', {});
  const items = (library.data ?? [])
    .filter((skill) => skill.source === 'mesa')
    .map(({ name }) => ({ value: name, name }));
  const without = (name: string) => skills.filter((each) => each !== name);
  return (
    <div className="flex max-w-80 flex-wrap items-center justify-end gap-1.5">
      {skills.map((name) => (
        <span
          key={name}
          className="flex items-center gap-1 rounded-md border bg-card py-0.5 pr-1 pl-2 text-xs"
        >
          {name}
          <button
            type="button"
            aria-label={`Remove ${name}`}
            className="rounded p-0.5 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
            onClick={() => onChange(without(name))}
          >
            <X aria-hidden className="size-3" />
          </button>
        </span>
      ))}
      <PickMenu
        label="Skills"
        search="Find a skill"
        empty="No skills"
        multiple
        items={items}
        picked={skills}
        onPick={(name) => onChange(skills.includes(name) ? without(name) : [...skills, name])}
        trigger={
          <Button type="button" variant="ghost" size="xs" aria-label="Add a skill">
            <Plus aria-hidden /> Add
          </Button>
        }
      />
    </div>
  );
}
