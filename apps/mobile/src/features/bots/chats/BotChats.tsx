import { type CallResult, shortAgo } from '@mesa/core/phone';
import { Suspense, use } from 'react';
import { View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { CardGroup } from '@/components/CardGroup';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { useNow } from '@/lib/useNow';
import { useOnFocus } from '@/lib/useOnFocus';
import type { MacRead } from '../../mac/tryCall';
import { useMacRead } from '../../mac/useMacRead';
import { stateColor, stateWords } from '../../sessions/sessionState';
import { botTarget } from '../botRows';
import { TargetRow } from '../TargetRow';

const STANDING: Record<string, string> = { closed: 'Closed', ended: 'Ended' };

function Rows({ read, mac }: { read: Promise<MacRead<CallResult<'bot-chats'>>>; mac: string }) {
  const { result, error } = use(read);
  const now = useNow();
  const chats = result?.chats ?? [];
  if (!chats.length) return error ? <ErrorNote text={error} /> : null;
  return (
    <View>
      <GroupHeader title="Other chats" count={chats.length} />
      <View className="mx-3">
        <CardGroup>
          {chats.map(({ id, title, standing, state, at }) => (
            <TargetRow
              key={id}
              color={standing === 'open' && state ? stateColor(state) : 'bg-muted-foreground/40'}
              title={title}
              detail={[STANDING[standing] ?? (state && stateWords(state)), at && shortAgo(at, now)]
                .filter(Boolean)
                .join(' · ')}
              target={botTarget(mac, { session: id })}
            />
          ))}
        </CardGroup>
      </View>
    </View>
  );
}

/** The chats beside the bot's Home, newest first; each opens as a session, where the person goes on with it. */
export function BotChats({ bot, mac }: { bot: string; mac: string }) {
  const { answer, again } = useMacRead({ method: 'bot-chats', bot });
  useOnFocus(again);
  return (
    <Suspense
      fallback={
        <View className="p-4">
          <BusyLine label="Reading its chats..." />
        </View>
      }
    >
      <Rows read={answer} mac={mac} />
    </Suspense>
  );
}
