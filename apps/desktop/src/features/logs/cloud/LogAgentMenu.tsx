import { AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';
import { ChevronDown } from 'lucide-react';
import { ChoiceMenuItem } from '@/components/controls/ChoiceMenuItem';
import { AgentMark } from '@/components/figures/AgentMark';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useLogAgent } from './useLogAgent';

export function LogAgentMenu() {
  const { preferred, picked, agent, name, choose } = useLogAgent();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="outline"
          size="sm"
          aria-label={`Log agent: ${name}${picked ? '' : ', Mesa default'}`}
          title="Agent for questions, queries and sessions"
        >
          <AgentMark agent={agent} />
          {name}
          <ChevronDown aria-hidden className="size-3.5 text-muted-foreground" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-60">
        <DropdownMenuLabel>Agent for Cloud logs</DropdownMenuLabel>
        <ChoiceMenuItem checked={!picked} onSelect={() => choose(undefined)}>
          <AgentMark agent={preferred} />
          <span>
            Mesa default
            <span className="block text-xs text-muted-foreground">{AGENT_LABELS[preferred]}</span>
          </span>
        </ChoiceMenuItem>
        <DropdownMenuSeparator />
        {AGENT_NAMES.map((item) => (
          <ChoiceMenuItem key={item} checked={picked === item} onSelect={() => choose(item)}>
            <AgentMark agent={item} />
            {AGENT_LABELS[item]}
          </ChoiceMenuItem>
        ))}
        <DropdownMenuSeparator />
        <p className="px-2 py-1 text-xs text-muted-foreground">
          Only Claude can read project code during questions. Follow-ups include earlier messages.
        </p>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
