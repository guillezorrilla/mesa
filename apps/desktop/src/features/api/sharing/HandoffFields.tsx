import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

export const locationFields = { repository: '', file: 'workspace.mesa-api.json' };
type Location = typeof locationFields;

export function HandoffFields({
  location,
  change,
  disabled,
}: {
  location: Location;
  change: (location: Location) => void;
  disabled: boolean;
}) {
  return (
    <fieldset disabled={disabled} className="grid gap-3 text-sm">
      <Label className="grid gap-2">
        Repository folder
        <Input
          value={location.repository}
          placeholder="/Users/me/Projects/fleet"
          onChange={(e) => change({ ...location, repository: e.target.value })}
        />
      </Label>
      <Label className="grid gap-2">
        Handoff file in repository
        <Input
          value={location.file}
          onChange={(e) => change({ ...location, file: e.target.value })}
        />
      </Label>
    </fieldset>
  );
}
