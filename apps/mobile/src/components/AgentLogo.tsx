import { AGENT_LOGO_PATHS } from '@mesa/core/phone';
import Bot from 'lucide-react-native/icons/bot';
import SquareTerminal from 'lucide-react-native/icons/square-terminal';
import Svg, { Path } from 'react-native-svg';
import { useCSSVariable } from 'uniwind';
import { Icon } from '@/components/ui/icon';

/** Each agent's colour token under its logo; Codex's logo is drawn in the text colour. */
const COLORS: Record<string, string> = {
  claude: '--color-agent-claude',
  antigravity: '--color-agent-antigravity',
};

/**
 * An agent's logo, `size` points wide; a terminal's mark with no agent, a bot's for an agent this
 * build has no logo of. Decoration: the row's words name what matters.
 */
export function AgentLogo({ agent, size }: { agent?: string; size: number }) {
  const color = useCSSVariable(COLORS[agent ?? ''] ?? '--color-foreground') as string;
  const path = agent && AGENT_LOGO_PATHS[agent];
  if (!path)
    return <Icon as={agent ? Bot : SquareTerminal} size={size} className="text-muted-foreground" />;
  return (
    <Svg accessible={false} width={size} height={size} viewBox="0 0 24 24">
      <Path d={path} fill={color} />
    </Svg>
  );
}
