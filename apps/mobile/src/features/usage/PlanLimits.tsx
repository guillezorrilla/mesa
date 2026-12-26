import { type AgentLimits, limitStatusText, limitTone, spanText } from '@mesa/core/phone';
import { Fragment } from 'react';
import { View } from 'react-native';
import { Separator } from '@/components/ui/separator';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

const TONE = { normal: 'bg-foreground', amber: 'bg-state-waiting', red: 'bg-state-failed' };

/** Each agent's plan limits as the Mac read them (#1315): a bar per window and when it resets. */
export function PlanLimits({ agents }: { agents: AgentLimits[] }) {
  if (!agents.length) return <Text variant="muted">No plan limits read on your Mac.</Text>;
  return (
    <View className="rounded-xl border border-border bg-card">
      {agents.map((agent, index) => (
        <Fragment key={agent.agent}>
          {index ? <Separator className="ml-4" /> : null}
          <View className="gap-3 px-4 py-3">
            <Text className="font-medium">
              {agent.name}
              {agent.plan ? <Text variant="muted"> {agent.plan}</Text> : null}
            </Text>
            {agent.limits?.length ? (
              agent.limits.map((limit) => (
                <View
                  key={limit.label}
                  accessible
                  accessibilityLabel={`${limit.window}, ${Math.round(limit.percent)} percent used`}
                  className="gap-1"
                >
                  <View className="flex-row justify-between">
                    <Text>{limit.window}</Text>
                    <Text className="font-mono">{Math.round(limit.percent)}%</Text>
                  </View>
                  <View className="h-1.5 overflow-hidden rounded-full bg-muted">
                    <View
                      className={cn('h-full', TONE[limitTone(limit.percent)])}
                      style={{ width: `${Math.min(100, limit.percent)}%` }}
                    />
                  </View>
                  {limit.resetsIn !== undefined ? (
                    <Text variant="muted">Resets in {spanText(limit.resetsIn * 1000)}</Text>
                  ) : null}
                </View>
              ))
            ) : (
              <Text variant="muted">{limitStatusText(agent)}</Text>
            )}
          </View>
        </Fragment>
      ))}
    </View>
  );
}
