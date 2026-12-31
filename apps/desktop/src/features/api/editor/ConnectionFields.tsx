import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { connectionFields, Material } from './send/connectionFields';

/** Where a send connects, supplied for that send and never saved. */
export function ConnectionFields({
  fields,
  material,
  change,
  kept,
}: {
  fields: ReturnType<typeof connectionFields>;
  material: Material;
  change: (material: Material) => void;
  /** Whether the workspace already keeps this one for the destination. */
  kept?: (key: string) => boolean;
}) {
  return fields.map(([key, label, example]) => (
    <Label key={key} htmlFor={`connection-${key}`} className="grid gap-1 text-sm">
      {label}
      <Input
        id={`connection-${key}`}
        autoComplete="off"
        required={!kept?.(key)}
        spellCheck={false}
        placeholder={kept?.(key) ? 'Kept for this origin' : example}
        value={material[key] ?? ''}
        onChange={(event) => change({ ...material, [key]: event.target.value || undefined })}
      />
    </Label>
  ));
}
