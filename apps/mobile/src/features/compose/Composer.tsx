import ArrowUp from 'lucide-react-native/icons/arrow-up';
import ImagePlus from 'lucide-react-native/icons/image-plus';
import { Suspense } from 'react';
import { View } from 'react-native';
import { RoundButton } from '@/components/RoundButton';
import { Input } from '@/components/ui/input';
import { appended } from './draftMap';
import { PhotoChip } from './PhotoChip';
import { PromptChips } from './PromptChips';
import { PHOTO_LIMIT } from './pickPhoto';
import { SendNote } from './SendNote';
import { usePrompts } from './usePrompts';
import type { Reply } from './useReply';

/**
 * The reply bar under a session: the last send's note, saved prompts, attached photos, then one
 * floating box as orca's composer, the draft over attach and send; what was sent shows in the
 * conversation above. iOS's own keyboard dictation types into it.
 */
export function Composer({ reply }: { reply: Reply }) {
  const { photos, setPhotos, picking, attach, send } = reply;
  const prompts = usePrompts();
  const empty = !send.draft.trim() && !photos.length;
  const submit = (yes = false) => {
    send.submit(photos, yes);
    setPhotos([]);
  };
  return (
    <View className="gap-2.5 bg-background px-3 pt-1.5 pb-2">
      <SendNote outcome={send.outcome} onSendAnyway={() => submit(true)} />
      <Suspense fallback={null}>
        <PromptChips
          prompts={prompts}
          onPick={(text) => send.setDraft(appended(send.draft, text))}
        />
      </Suspense>
      <View className="rounded-3xl border border-border bg-card p-3">
        {photos.length ? (
          <View className="flex-row flex-wrap gap-3 pb-2">
            {photos.map((uri, index) => (
              <PhotoChip
                key={uri}
                uri={uri}
                number={index + 1}
                onRemove={() => setPhotos(photos.filter((_, i) => i !== index))}
              />
            ))}
          </View>
        ) : null}
        <Input
          multiline
          value={send.draft}
          onChangeText={send.setDraft}
          placeholder="Reply to this session"
          accessibilityLabel="Reply"
          className="max-h-40 min-h-8 rounded-none border-0 bg-transparent px-1.5 py-1 shadow-none dark:bg-transparent"
        />
        <View className="mt-2 flex-row items-center justify-between">
          <RoundButton
            icon={ImagePlus}
            label="Attach photos"
            disabled={picking || send.pending || photos.length >= PHOTO_LIMIT}
            onPress={attach}
          />
          <RoundButton
            icon={ArrowUp}
            label="Send"
            bright={!empty}
            disabled={empty || picking || send.pending}
            onPress={() => submit()}
          />
        </View>
      </View>
    </View>
  );
}
