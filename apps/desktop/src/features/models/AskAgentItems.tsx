import { AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';
import { ChoiceMenuItem } from '@/components/controls/ChoiceMenuItem';
import { AgentMark } from '@/components/figures/AgentMark';
import { DropdownMenuLabel, DropdownMenuSeparator } from '@/components/ui/dropdown-menu';
import type { AskAgent } from './useAskAgent';

/** A menu's choice of who answers: the default, or one of the agents. */
export function AskAgentItems(props: {
  agents: AskAgent;
  /** What the menu picks an agent for. */
  title: string;
  /** Whose default it is with none chosen: `Mesa default`. */
  fallback: string;
  note?: string;
}) {
  const { preferred, picked, choose } = props.agents;
  return (
    <div className="w-60">
      <DropdownMenuLabel>{props.title}</DropdownMenuLabel>
      <ChoiceMenuItem checked={!picked} onSelect={() => choose(undefined)}>
        {preferred && <AgentMark agent={preferred} />}
        <span>
          {props.fallback}
          {preferred && (
            <span className="block text-xs text-muted-foreground">{AGENT_LABELS[preferred]}</span>
          )}
        </span>
      </ChoiceMenuItem>
      <DropdownMenuSeparator />
      {AGENT_NAMES.map((item) => (
        <ChoiceMenuItem key={item} checked={picked === item} onSelect={() => choose(item)}>
          <AgentMark agent={item} />
          {AGENT_LABELS[item]}
        </ChoiceMenuItem>
      ))}
      {props.note && (
        <>
          <DropdownMenuSeparator />
          <p className="px-2 py-1 text-xs text-muted-foreground">{props.note}</p>
        </>
      )}
    </div>
  );
}
