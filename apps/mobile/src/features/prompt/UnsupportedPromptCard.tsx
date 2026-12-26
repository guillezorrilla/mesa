import { View } from 'react-native';
import { StateDot } from '@/components/StateDot';
import { Card, CardHeader, CardTitle } from '@/components/ui/card';
import { Text } from '@/components/ui/text';
import { UNSUPPORTED_TEXT, UNSUPPORTED_TITLE } from './promptText';

/** A prompt Mesa cannot answer from the phone: it says to answer it at the Mac. */
export function UnsupportedPromptCard() {
  return (
    <Card className="mx-3 mb-1.5 gap-4 border-state-waiting/50 py-4">
      <CardHeader className="gap-2 px-4">
        <View className="flex-row items-center gap-2">
          <StateDot color="bg-state-waiting" />
          <CardTitle className="shrink">{UNSUPPORTED_TITLE}</CardTitle>
        </View>
        <Text variant="muted">{UNSUPPORTED_TEXT}</Text>
      </CardHeader>
    </Card>
  );
}
