import ArrowUp from 'lucide-react-native/icons/arrow-up';
import ImagePlus from 'lucide-react-native/icons/image-plus';
import { Suspense } from 'react';
import { Alert, ScrollView, View } from 'react-native';
import { RoundButton } from '@/components/RoundButton';
import { Input } from '@/components/ui/input';
import { Separator } from '@/components/ui/separator';
import { SessionLinks } from '../sessions/SessionLinks';
import { ModelBar } from './ModelBar';
import { PhotoChip } from './PhotoChip';
import { PromptMenu } from './PromptMenu';
import { PHOTO_LIMIT } from './pickPhoto';
import { SendNote } from './SendNote';
import { useModelSettings } from './useModelSettings';
import { usePrompts } from './usePrompts';
import type { Reply } from './useReply';

/** Keep the writing area full width, with the session's workspace and actions in one row below. */
type Props = {
  id: string;
  reply: Reply;
  needsPhotoUpdate?: boolean;
  settings?: ReturnType<typeof useModelSettings>;
};

export function ChatComposer(props: Props) {
  const settings = useModelSettings(props.id);
  return <Composer {...props} settings={settings} />;
}

export function Composer({ id, reply, needsPhotoUpdate, settings }: Props) {
  const { photos, setPhotos, picking, attach, send } = reply;
  const prompts = usePrompts();
  const empty = !send.draft.trim() && !photos.length;
  const explainPhotos = () =>
    Alert.alert(
      'Photo replies',
      'This version of Mesa on your Mac only accepts photos in Claude Code. You can still send text.',
    );
  const submit = (yes = false) => {
    if (settings?.pending && settings.result) return;
    if (needsPhotoUpdate && photos.length) return explainPhotos();
    send.submit(photos, yes);
    setPhotos([]);
  };
  return (
    <View className="gap-2.5 bg-background px-3 pt-1.5 pb-2">
      {settings ? <ModelBar settings={settings} /> : null}
      <SendNote outcome={send.outcome} onSendAnyway={() => submit(true)} />
      <View className="rounded-2xl border border-border bg-card">
        {photos.length ? (
          <ScrollView
            horizontal
            keyboardShouldPersistTaps="handled"
            contentContainerClassName="gap-3 px-4 pt-4"
          >
            {photos.map((uri, index) => (
              <PhotoChip
                key={uri}
                uri={uri}
                number={index + 1}
                onRemove={() => setPhotos(photos.filter((_, i) => i !== index))}
              />
            ))}
          </ScrollView>
        ) : null}
        <Input
          multiline
          value={send.draft}
          onChangeText={send.setDraft}
          placeholder="Reply to this session"
          accessibilityLabel="Reply"
          className="max-h-40 rounded-none border-0 bg-transparent px-4 py-3 shadow-none dark:bg-transparent"
        />
        <Separator className="mx-3 w-auto" />
        <View className="flex-row items-center gap-2 px-3 py-1">
          <RoundButton
            icon={ImagePlus}
            label="Attach photos"
            disabled={picking || send.pending || photos.length >= PHOTO_LIMIT}
            onPress={needsPhotoUpdate ? explainPhotos : attach}
          />
          <Suspense fallback={null}>
            <PromptMenu id={id} prompts={prompts} />
          </Suspense>
          <Separator orientation="vertical" className="h-5" />
          <SessionLinks id={id} compact />
          <RoundButton
            icon={ArrowUp}
            label="Send"
            bright={!empty}
            disabled={empty || picking || send.pending || (settings?.pending && !!settings.result)}
            onPress={() => submit()}
          />
        </View>
      </View>
    </View>
  );
}
