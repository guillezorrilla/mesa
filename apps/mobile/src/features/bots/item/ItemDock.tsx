import { botLabel, type PhoneBotItem } from '@mesa/core/phone';
import { View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { Text } from '@/components/ui/text';
import { SLOW_MS } from '../../mac/slowCall';
import { useMac } from '../../mac/useMac';
import { SaidNote } from '../say/SaidNote';
import { SayBar } from '../say/SayBar';
import { useSay } from '../say/useSay';
import { AskCard } from './AskCard';
import { openAsk } from './itemLook';

/** The longest comment or answer the Mac takes. */
const MAX = 4_000;

/** Under an item: what it asks, with its options, or a comment to its bot; a closed one takes neither. */
export function ItemDock({
  item,
  mac,
  need: opened,
  onChange,
}: {
  item: PhoneBotItem;
  mac: string;
  need?: string;
  onChange: () => void;
}) {
  const link = useMac();
  const ask = openAsk(item, opened);
  const need = ask?.id;
  const { id } = item;
  const say = useSay(
    need ? `need:${need}` : `item:${id}`,
    ({ text, key, yes }) =>
      need
        ? link.call({ method: 'bot-answer', id, need, text, key, ...(yes ? { yes } : {}) }, SLOW_MS)
        : link.call({ method: 'bot-comment', id, text, key, ...(yes ? { yes } : {}) }, SLOW_MS),
    onChange,
  );
  const bot = item.bot ? botLabel(item.bot) : 'its bot';
  const note =
    say.pending && !ask ? (
      <BusyLine label="Sending..." />
    ) : (
      <SaidNote
        outcome={say.outcome}
        mac={mac}
        onSendAnyway={() => say.say({ text: say.outcome.text, yes: true })}
      />
    );
  if (item.group === 'closed')
    return (
      <View className="gap-2 px-4 py-3">
        {note}
        <Text variant="muted">This item is closed. Open it again on your Mac to comment.</Text>
      </View>
    );
  return (
    <>
      <View className="px-3 pt-1.5 pb-2">{note}</View>
      {ask ? (
        <AskCard
          key={need}
          ask={ask}
          from={ask.kind === 'question' ? 'Its worker' : bot}
          mac={mac}
          max={MAX}
          say={say}
        />
      ) : (
        <View className="px-3 pb-2">
          <SayBar say={say} label={`Comment to ${bot}`} max={MAX} />
        </View>
      )}
    </>
  );
}
