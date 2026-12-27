import { type PhoneAutomation, relativeAgo } from '@mesa/core/phone';
import { Switch, View } from 'react-native';
import { CardGroup } from '@/components/CardGroup';
import { Section } from '@/components/Section';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { STATUS } from './runStatus';
import { useAutomation } from './useAutomation';

type Props = { rule: PhoneAutomation; now: number; again: () => Promise<void> };

export function AutomationDetail({ rule, now, again }: Props) {
  const { enabled, busy, running, toggle, runNow } = useAutomation(rule, again);
  const reason = 'reason' in rule.run ? rule.run.reason : undefined;
  return (
    <>
      <CardGroup>
        <View className="flex-row items-center gap-3 p-4">
          <View className="flex-1 gap-1">
            <Text className="font-medium">{enabled ? 'On' : 'Off'}</Text>
            <Text variant="muted">{rule.when}</Text>
          </View>
          <View className="min-h-12 justify-center">
            <Switch
              accessibilityLabel={rule.name}
              value={enabled}
              disabled={busy}
              onValueChange={toggle}
            />
          </View>
        </View>
      </CardGroup>
      <View className="gap-2">
        <Button disabled={busy || !!reason} accessibilityHint={reason} onPress={runNow}>
          <Text>{running ? 'Running now' : 'Run now'}</Text>
        </Button>
        {'target' in rule.run && rule.run.target ? (
          <Text variant="muted" className="text-center">
            For {rule.run.target}
          </Text>
        ) : null}
        {reason ? (
          <Text variant="muted" className="text-center">
            {reason}
          </Text>
        ) : null}
      </View>
      <Section title="Last 10 runs">
        {rule.runs.length ? (
          <CardGroup>
            {rule.runs.map((run) => (
              <View key={run.id} className="flex-row items-center gap-3 px-4 py-3">
                <View className="flex-1">
                  <Text className={run.status === 'failed' ? 'text-state-failed' : undefined}>
                    {STATUS[run.status]}
                  </Text>
                  {run.phone ? <Text variant="muted">Started from the phone</Text> : null}
                </View>
                <Text variant="muted" className="tabular-nums">
                  {relativeAgo(run.at, now)}
                </Text>
              </View>
            ))}
          </CardGroup>
        ) : (
          <Text variant="muted">No runs yet.</Text>
        )}
      </Section>
    </>
  );
}
