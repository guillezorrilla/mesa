import { Sparkles } from 'lucide-react';
import { SplitButton } from '@/components/controls/SplitButton';
import { LogAgentItems } from './LogAgentItems';
import { useLogAgent } from './useLogAgent';

/** Submits a question about the logs to the agent it names; its arrow has the others. */
export function LogAskButton(props: {
  busy: boolean;
  /** There is no question yet. */
  empty: boolean;
  size?: 'default' | 'sm';
  variant?: 'default' | 'outline';
}) {
  const { name } = useLogAgent();
  return (
    <SplitButton
      type="submit"
      size={props.size}
      variant={props.variant}
      disabled={props.busy}
      blocked={props.empty}
      menuLabel="Choose who to ask"
      menu={<LogAgentItems />}
    >
      <Sparkles aria-hidden />
      {props.busy ? 'Asking' : `Ask ${name}`}
    </SplitButton>
  );
}
