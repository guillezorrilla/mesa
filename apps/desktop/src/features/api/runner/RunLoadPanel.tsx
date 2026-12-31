import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { LoadSettings } from './useLoad';

export function RunLoadPanel({ load }: { load: LoadSettings }) {
  return (
    <div className="grid gap-4">
      <Label htmlFor="api-run-load" className="flex items-center gap-2">
        <Checkbox
          id="api-run-load"
          checked={load.on}
          onCheckedChange={(on) => load.setOn(on === true)}
        />
        Repeat the selection as a load run
      </Label>
      {load.on && (
        <div className="grid grid-cols-2 gap-3">
          {load.fields.map((field) => (
            <Label
              key={field.id}
              htmlFor={`api-run-load-${field.id}`}
              className="grid content-start gap-1"
            >
              {field.label}
              <Input
                id={`api-run-load-${field.id}`}
                type="number"
                required={!field.optional}
                min={field.min}
                max={field.max}
                placeholder={field.optional ? 'No limit' : undefined}
                value={field.value}
                onChange={(e) => field.set(e.target.value)}
              />
            </Label>
          ))}
        </div>
      )}
      <p className="text-muted-foreground text-xs">
        Load goes to localhost or a loopback IP only. Every repeat sends real requests, so use a
        server whose data you can lose.
      </p>
    </div>
  );
}
