import { ChevronDown } from 'lucide-react';
import { AgentMark } from '@/components/figures/AgentMark';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { LogAgentItems } from './LogAgentItems';
import { useLogAgent } from './useLogAgent';

export function LogAgentMenu() {
  const { picked, agent, name } = useLogAgent();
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
      <DropdownMenuContent align="end">
        <LogAgentItems />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
