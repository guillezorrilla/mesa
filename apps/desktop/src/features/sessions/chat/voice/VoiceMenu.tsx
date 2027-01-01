import { AudioLines, Volume2 } from 'lucide-react';
import { use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { DropdownMenuCheckboxItem } from '@/components/ui/dropdown-menu';
import { VoiceContext } from './useChatVoice';

/** Speak replies and hands-free, in the tools of a bot's message box. */
export function VoiceItems() {
  const voice = use(VoiceContext);
  if (!voice) return null;
  const { handsFree } = voice;
  return (
    <>
      <DropdownMenuCheckboxItem checked={voice.replies} onCheckedChange={voice.speakReplies}>
        <Volume2 />
        Speak replies
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        checked={handsFree.on}
        onCheckedChange={(on) => (on ? handsFree.start() : handsFree.end())}
      >
        <AudioLines />
        Hands-free
      </DropdownMenuCheckboxItem>
    </>
  );
}

/** Shows that replies are spoken in this chat, and turns it off. */
export function SpeakingReplies() {
  const voice = use(VoiceContext);
  return (
    voice?.replies && (
      <IconButton
        icon={Volume2}
        label="Stop speaking replies"
        onClick={() => voice.speakReplies(false)}
      />
    )
  );
}
