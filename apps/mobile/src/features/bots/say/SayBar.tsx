import ArrowUp from 'lucide-react-native/icons/arrow-up';
import { View } from 'react-native';
import { RoundButton } from '@/components/RoundButton';
import { Input } from '@/components/ui/input';
import type { Say } from './useSay';

/** One field and Send, for a few words; they stay in it until the Mac has them. */
export function SayBar({ say, label, max }: { say: Say; label: string; max: number }) {
  const empty = !say.draft.trim();
  return (
    <View className="flex-row items-end gap-2 rounded-2xl border border-border bg-card py-1 pr-2">
      <Input
        multiline
        value={say.draft}
        onChangeText={say.setDraft}
        editable={!say.pending}
        maxLength={max}
        placeholder={label}
        accessibilityLabel={label}
        className="max-h-40 flex-1 rounded-none border-0 bg-transparent px-4 shadow-none dark:bg-transparent"
      />
      <View className="pb-1">
        <RoundButton
          icon={ArrowUp}
          label={say.pending ? 'Sending' : 'Send'}
          bright={!empty && !say.pending}
          disabled={empty || say.pending}
          onPress={() => say.say()}
        />
      </View>
    </View>
  );
}
