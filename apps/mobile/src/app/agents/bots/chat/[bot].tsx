import { useLocalSearchParams } from 'expo-router';
import { NewChatScreen } from '@/features/bots/chats/NewChatScreen';

/** A new chat with a bot, `/agents/bots/chat/<bot>`; `separate` beside its Home chat. */
export default function NewChat() {
  const { bot, name, mac, separate } = useLocalSearchParams<{
    bot: string;
    name: string;
    mac: string;
    separate?: string;
  }>();
  return <NewChatScreen bot={bot} name={name} mac={mac} separate={separate === 'yes'} />;
}
