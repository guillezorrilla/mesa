import type { BotItem } from '@mesa/core';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';

/** Names the items that ask the person something, before any of them is closed unanswered. */
export function CloseAskingDialog(props: {
  asking: readonly BotItem[];
  /** How many close with them that ask nothing. */
  others?: number;
  onAll: () => void;
  /** Closes those alone. */
  onOthers?: () => void;
  onCancel: () => void;
}) {
  const { asking, others = 0 } = props;
  const all = asking.length === 1 && !others ? 'Close it unanswered' : 'Close all';
  const rest = others > 0 && props.onOthers;
  return (
    <ActionDialog
      testId="close-asking-dialog"
      title={asking.length === 1 ? '1 item waits on you' : `${asking.length} items wait on you`}
      description={`Closed now, what ${asking.length === 1 ? 'it asks' : 'they ask'} stays unanswered.`}
      submit={
        rest
          ? { label: `Close the other ${others}`, testId: 'close-others', disabled: false }
          : { label: all, testId: 'close-all', disabled: false, variant: 'destructive' }
      }
      aside={
        rest && (
          <Button type="button" variant="ghost" className="text-destructive" onClick={props.onAll}>
            {all}
          </Button>
        )
      }
      onCancel={props.onCancel}
      onSubmit={rest || props.onAll}
    >
      <ul aria-label="Items that wait on you" className="space-y-1 text-sm">
        {asking.map(({ id, number, title }) => (
          <li key={id} className="flex gap-2">
            <span className="text-muted-foreground tabular-nums">#{number}</span>
            <span className="min-w-0 break-words">{title}</span>
          </li>
        ))}
      </ul>
    </ActionDialog>
  );
}
