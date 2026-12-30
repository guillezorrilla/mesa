import { CodeXml, FlaskConical, Pencil } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { followUps } from './followUps';

type Action = keyof typeof followUps;
const icons = { code: CodeXml, request: Pencil, regression: FlaskConical };

export function FollowUpActions({
  choose,
  disabled,
  canEdit,
}: {
  choose: (action: Action) => void;
  disabled: boolean;
  canEdit: boolean;
}) {
  return (
    <fieldset aria-label="Next steps" disabled={disabled} className="flex flex-wrap gap-1.5">
      {(['code', 'request', 'regression'] as const).map((key) => {
        if (key === 'request' && !canEdit) return null;
        const Icon = icons[key];
        return (
          <Button
            key={key}
            type="button"
            variant="outline"
            size="sm"
            className="text-xs"
            onClick={() => choose(key)}
          >
            <Icon aria-hidden />
            {followUps[key].label}
          </Button>
        );
      })}
    </fieldset>
  );
}
