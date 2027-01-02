import { Clock3, TriangleAlert } from 'lucide-react';
import { type ReactNode, useId, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';

/** One of a bot's settings: its name and what it does, its control at the right, what it waits for. */
export function SettingLine(props: {
  label: string;
  hint?: ReactNode;
  /** The control's id, which the name labels. */
  htmlFor?: string;
  /** The change waits for the bot's next session. */
  waits?: boolean;
  control: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="space-y-1.5">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5">
        <div className="min-w-40 flex-1">
          <label htmlFor={props.htmlFor} className="text-sm">
            {props.label}
          </label>
          {props.hint && <Muted size="xs">{props.hint}</Muted>}
        </div>
        {props.control}
      </div>
      {props.waits && <Waits />}
      {props.children}
    </div>
  );
}

/** The mark of a change that the bot's running session does not have yet. */
export const Waits = ({ children = 'Waits for its next session' }: { children?: ReactNode }) => (
  <p className="flex items-center gap-1.5 text-muted-foreground text-xs">
    <Clock3 aria-hidden className="size-3.5 shrink-0" /> {children}
  </p>
);

/** What a change lets the bot do unasked, which the person ticks before it is saved. */
export function WidenWarning(props: {
  bot: string;
  title: string;
  children: ReactNode;
  onAgree: () => void;
  onCancel: () => void;
}) {
  const [agreed, setAgreed] = useState(false);
  return (
    <div
      role="alert"
      data-testid="bot-widens"
      className="space-y-2 rounded-md border border-state-waiting bg-state-waiting/10 p-3 text-sm"
    >
      <p className="flex items-center gap-2 font-medium">
        <TriangleAlert aria-hidden className="size-4 shrink-0 text-state-waiting" />
        {props.title}
      </p>
      <p className="pl-6 text-muted-foreground text-xs">{props.children}</p>
      <div className="pl-6 text-xs">
        <WidenTick bot={props.bot} agreed={agreed} onAgree={setAgreed} />
      </div>
      <div className="flex gap-1.5 pl-6">
        <Button type="button" size="xs" disabled={!agreed} onClick={props.onAgree}>
          Save
        </Button>
        <Button type="button" size="xs" variant="outline" onClick={props.onCancel}>
          Cancel
        </Button>
      </div>
    </div>
  );
}

/** The person's yes to a change that lets the bot do more unasked. */
export function WidenTick(props: {
  bot: string;
  agreed: boolean;
  onAgree: (agreed: boolean) => void;
  /** It shows as the person asked to read what it agrees to. */
  autoFocus?: boolean;
}) {
  const tick = useId();
  return (
    <div className="flex items-center gap-2">
      <Checkbox
        id={tick}
        autoFocus={props.autoFocus}
        checked={props.agreed}
        onCheckedChange={(checked) => props.onAgree(checked === true)}
      />
      <label htmlFor={tick}>Yes, let {props.bot} do this</label>
    </div>
  );
}
