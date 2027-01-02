import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useSavedText } from '@/lib/useSavedText';
import { AvatarButton } from '../../../avatar/AvatarPicker';
import { Waits } from '../../../edit/SettingLine';
import { SavedInput } from '../SavedInput';
import type { PageProps } from '../settingsWork';

/** Who the bot is: its picture, its name and what it is for. */
export function AboutPage({ work, draft }: PageProps) {
  const { name, purpose } = work.detail;
  const { field } = useSavedText({
    value: purpose,
    multiline: true,
    onSave: (text) => draft.edit({ purpose: String(text) }),
    onRevert: draft.forgive,
  });
  return (
    <>
      <div className="flex items-center gap-5">
        <AvatarButton
          avatar={draft.words.avatar}
          size={64}
          onPick={(avatar) => draft.edit({ avatar })}
        />
        <div className="min-w-0 flex-1 space-y-2">
          <Label htmlFor="bot-name">Name</Label>
          <SavedInput
            id="bot-name"
            saved={name}
            needed="A bot needs a name."
            onSave={(next) => draft.edit({ name: next })}
            onRevert={draft.forgive}
          />
        </div>
      </div>
      <div className="space-y-2">
        <Label htmlFor="bot-purpose">Purpose</Label>
        <Textarea id="bot-purpose" rows={7} {...field} />
        {draft.waits('purpose') && <Waits />}
      </div>
    </>
  );
}
