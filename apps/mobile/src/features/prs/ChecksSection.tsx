import type { PhonePrDetail } from '@mesa/core/phone';
import { View } from 'react-native';
import { CardGroup } from '@/components/CardGroup';
import { Section } from '@/components/Section';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { CheckRow } from './CheckRow';
import { checkColor, checkSummary } from './prText';

/**
 * The head commit's checks on a card edged in their rolled-up state, then Merge, which asks the
 * method and confirms over a failing check. A failing check offers Send to the session working on
 * the branch.
 */
export function ChecksSection({
  pr,
  onSend,
  onMerge,
  busy,
}: {
  pr: PhonePrDetail;
  onSend: () => void;
  onMerge: () => void;
  busy: boolean;
}) {
  const failing = pr.checks === 'failing';
  const sends = failing && pr.owner;
  const merges = pr.state === 'open' && pr.provider === 'github';
  return (
    <Section title="Checks">
      <CardGroup>
        <View>
          <View className={cn('h-1', checkColor(pr.checks))} />
          <Text className="px-4 py-3 font-medium">{checkSummary(pr.checkList)}</Text>
        </View>
        {pr.checkList.map((check) => (
          <CheckRow key={check.name} check={check} />
        ))}
        {sends || merges ? (
          <View className="gap-2 p-4">
            {sends ? (
              <Button variant="outline" disabled={busy} onPress={onSend}>
                <Text>Send to the session</Text>
              </Button>
            ) : null}
            {merges ? (
              <Button variant={failing ? 'outline' : 'default'} disabled={busy} onPress={onMerge}>
                <Text className={cn(failing && 'text-destructive')}>Merge...</Text>
              </Button>
            ) : null}
          </View>
        ) : null}
      </CardGroup>
    </Section>
  );
}
