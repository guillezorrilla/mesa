import { View } from 'react-native';
import { AgentLogo } from './AgentLogo';
import { StateDot } from './StateDot';

/**
 * What a session's row leads with: its agent's logo on a soft tile, its state's dot (a stateColor
 * class) on the corner. A row from a Mac too old to name its agent leads with the dot alone.
 */
export function AgentMark({
  agent,
  terminal = false,
  stateColor,
}: {
  agent?: string;
  terminal?: boolean;
  stateColor: string;
}) {
  if (!agent && !terminal)
    return (
      <View className="size-8 items-center justify-center">
        <StateDot color={stateColor} />
      </View>
    );
  return (
    <View className="size-8 items-center justify-center rounded-lg bg-secondary">
      <AgentLogo agent={agent} size={17} />
      <View className="absolute -right-1 -bottom-1 rounded-full bg-card p-0.5">
        <StateDot color={stateColor} />
      </View>
    </View>
  );
}
