import { router } from 'expo-router';
import { View } from 'react-native';
import { ErrorNote } from '@/components/ErrorNote';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { SendNote } from '../../compose/SendNote';
import { botTarget } from '../botRows';
import { saidText } from './saidText';
import type { SayOutcome } from './useSay';

/** What the last words to a bot came to, with Send anyway past an ask, and the chat to look in when it is unsure. */
export function SaidNote({
  outcome: { said, error },
  mac,
  onSendAnyway,
}: {
  outcome: SayOutcome;
  mac: string;
  onSendAnyway: () => void;
}) {
  if (error) return <ErrorNote text={error} />;
  const text = said && saidText(said);
  if (!text) return null;
  if (said.status === 'held' || said.status === 'stale')
    return (
      <Text accessibilityLiveRegion="polite" variant="muted">
        {text}
      </Text>
    );
  const chat = botTarget(mac, { session: said.session });
  return (
    <View className="gap-2">
      <SendNote
        outcome={{ result: { status: said.status as 'ask', reason: said.reason } }}
        onSendAnyway={onSendAnyway}
      />
      {said.status === 'uncertain' && chat ? (
        <Button size="sm" variant="outline" className="self-end" onPress={() => router.push(chat)}>
          <Text>Open chat</Text>
        </Button>
      ) : null}
    </View>
  );
}
