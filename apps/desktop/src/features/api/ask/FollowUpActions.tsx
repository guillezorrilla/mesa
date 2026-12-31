import { FlaskConical, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { followUps } from './followUps';

type Action = keyof typeof followUps;
const icons = { request: Pencil, regression: FlaskConical };

/** What can follow an answer: `children` is the main step, over the ones that write a question. */
export function FollowUpActions({
  choose,
  disabled,
  canEdit,
  children,
}: {
  choose: (action: Action) => void;
  disabled: boolean;
  canEdit: boolean;
  children?: ReactNode;
}) {
  return (
    <fieldset
      aria-label="Next steps"
      disabled={disabled}
      className="mt-2 grid grid-cols-2 gap-2 border-t pt-4"
    >
      {children}
      {(['request', 'regression'] as const).map((key) => {
        if (key === 'request' && !canEdit) return null;
        const Icon = icons[key];
        return (
          <Button
            key={key}
            type="button"
            variant="outline"
            size="sm"
            className={canEdit ? 'text-xs' : 'col-span-full text-xs'}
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
