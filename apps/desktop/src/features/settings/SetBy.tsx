import { Lock } from 'lucide-react';
import { useCompany } from './useSettings';

/** That the company set something, and what opens its page. */
export function SetByLine(props: { name: string; show: () => void }) {
  return (
    <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
      <Lock role="img" aria-label="Locked" aria-hidden={false} className="size-3" />
      <button
        type="button"
        className="rounded-sm underline decoration-border underline-offset-4 outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/80"
        onClick={props.show}
      >
        Set by {props.name}
      </button>
    </p>
  );
}

/** In the place of a setting's control: its value in words, and who set it. */
export function SetBy(props: { id?: string; value: string }) {
  const company = useCompany();
  if (!company) return null;
  return (
    <div data-testid="set-by" className="grid justify-items-end gap-0.5">
      <output id={props.id} className="max-w-72 truncate text-sm font-medium" title={props.value}>
        {props.value}
      </output>
      <SetByLine name={company.name} show={company.show} />
    </div>
  );
}
