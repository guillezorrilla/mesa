import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { connectionFields, Material } from './send/connectionFields';

/** Where a send connects, supplied for that send and never saved. */
export function ConnectionFields({
  fields,
  material,
  change,
}: {
  fields: ReturnType<typeof connectionFields>;
  material: Material;
  change: (material: Material) => void;
}) {
  return fields.map(([key, label, example]) => (
    <Label key={key} htmlFor={`connection-${key}`} className="grid gap-1 text-sm">
      {label}
      <Input
        id={`connection-${key}`}
        autoComplete="off"
        required
        spellCheck={false}
        placeholder={example}
        value={material[key] ?? ''}
        onChange={(event) => change({ ...material, [key]: event.target.value })}
      />
    </Label>
  ));
}
