import { agentLabel, type CallResult } from '@mesa/core/phone';
import Monitor from 'lucide-react-native/icons/monitor';
import { type ReactNode, Suspense, use, useRef } from 'react';
import { View } from 'react-native';
import { BusyScreen } from '@/components/BusyScreen';
import { EmptyState } from '@/components/EmptyState';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { Screen } from '@/components/Screen';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import { useOnFocus } from '@/lib/useOnFocus';
import { useRepeatWhileActive } from '@/lib/useRepeatWhileActive';
import { matchesText } from '../../lib/matchesText';
import type { MacRead } from '../mac/tryCall';
import { useMacRead } from '../mac/useMacRead';
import { AutomationDetail } from './AutomationDetail';
import { AutomationRow } from './AutomationRow';

type Props = { header?: ReactNode; name?: string; query?: string };

export function AutomationsScreen(props: Props) {
  const { answer, again } = useMacRead({ method: 'automations' });
  const first = useRef(true);
  useOnFocus(() => {
    if (!first.current) void again();
    first.current = false;
  });
  useRepeatWhileActive(60_000, again);
  return (
    <Suspense fallback={<BusyScreen header={props.header} label="Reading automations..." />}>
      <Body {...props} answer={answer} again={again} />
    </Suspense>
  );
}

function Body({
  header,
  name,
  query = '',
  answer,
  again,
}: Props & {
  answer: Promise<MacRead<CallResult<'automations'>>>;
  again: () => Promise<void>;
}) {
  const { result, error, unanswered } = use(answer);
  const now = useNow();
  const rules = result?.rules ?? [];
  const rule = rules.find((r) => r.name === name);
  const matches = rules.filter((item) =>
    matchesText(query, item.name, item.when, item.agent ? agentLabel(item.agent) : undefined),
  );
  const positions = new Map(
    matches.map((item, i) => [item, { first: i === 0, last: i === matches.length - 1 }]),
  );
  return (
    <Screen header={header}>
      {error ? (
        <>
          {unanswered && !result ? (
            <EmptyState
              icon={Monitor}
              title="Update Mesa on your Mac to see automations"
              line="This Mac is online but did not answer the request."
            />
          ) : (
            <ErrorNote text={error} />
          )}
          <Button variant="outline" onPress={again}>
            <Text>Try again</Text>
          </Button>
        </>
      ) : null}
      {result && !result.installed && rules.length ? (
        <Text variant="muted">
          Scheduled runs are off on this Mac. Turn on the scheduler in Mesa to run enabled rules
          automatically.
        </Text>
      ) : null}
      {name ? (
        rule ? (
          <AutomationDetail rule={rule} now={now} again={again} />
        ) : result ? (
          <Text>This rule is no longer available.</Text>
        ) : null
      ) : rules.length ? (
        <View className="-mx-4">
          {matches.length ? (
            <GroupHeader title="Rules" count={matches.length} />
          ) : (
            <Text variant="muted" className="px-4 py-8 text-center">
              No matching automations.
            </Text>
          )}
          {/* Keep pending switches mounted even when search hides their rows. */}
          {rules.map((item) => (
            <AutomationRow
              key={item.name}
              rule={item}
              now={now}
              again={again}
              position={positions.get(item)}
            />
          ))}
        </View>
      ) : result ? (
        <Text variant="muted">No automations on this Mac.</Text>
      ) : null}
    </Screen>
  );
}
