import type { PhoneDetail } from '@mesa/core/phone';
import { View } from 'react-native';
import { Text } from '@/components/ui/text';
import { LiveLine } from '../steps/LiveLine';
import type { Live } from '../steps/liveOf';
import { PlanProgress } from './chat/PlanProgress';
import { QueuedList } from './QueuedList';

/**
 * The bottom of a session's conversation, just above the reply bar: while it works, its live line
 * (`live`), and replies waiting for its turn.
 */
export function ChatBottom({
  detail,
  live,
  onChange,
}: {
  detail: PhoneDetail;
  live?: Live;
  onChange: () => void;
}) {
  const { row } = detail;
  const hidden = (row.queued ?? 0) - detail.queued.length;
  const plan = detail.steps?.find((step) => step.plan?.length)?.plan;
  return (
    <View className="gap-4 px-4 pt-4 pb-3">
      {plan ? <PlanProgress plan={plan} /> : null}
      {live ? <LiveLine step={live.step} /> : null}
      {detail.queued.length ? (
        <QueuedList id={row.id} queued={detail.queued} onChange={onChange} />
      ) : null}
      {hidden > 0 ? (
        <Text variant="muted">
          {hidden} more queued on your Mac. They will appear as earlier replies leave the queue.
        </Text>
      ) : null}
    </View>
  );
}
