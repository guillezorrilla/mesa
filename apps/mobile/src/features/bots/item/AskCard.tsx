import type { PhoneItemNeed } from '@mesa/core/phone';
import { router } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import { DockCard } from '../../prompt/DockCard';
import { OptionRow } from '../../prompt/OptionRow';
import type { Say } from '../say/useSay';

/** What an item asks: an option or the person's own words, sent with one button. */
export function AskCard({
  ask,
  from,
  mac,
  max,
  say,
}: {
  ask: PhoneItemNeed;
  from: string;
  mac: string;
  max: number;
  say: Say;
}) {
  const [picked, setPicked] = useState<string>();
  const own = say.draft.trim();
  const answer = own || picked;
  const options = ask.options ?? [];
  return (
    <DockCard
      says={`${from} asks`}
      foot={
        say.pending ? (
          <BusyLine label="Sending your answer..." />
        ) : (
          <View className="flex-row gap-2">
            {ask.kind === 'gate' && ask.id ? (
              <Button
                variant="secondary"
                onPress={() =>
                  router.push({
                    pathname: '/agents/gates/[id]',
                    params: { id: ask.id as string, mac },
                  })
                }
              >
                <Text>Advice</Text>
              </Button>
            ) : null}
            <Button className="flex-1" disabled={!answer} onPress={() => say.say({ text: answer })}>
              <Text>Send answer</Text>
            </Button>
          </View>
        )
      }
    >
      <Text selectable role="heading" className="font-semibold text-[17px] leading-6">
        {ask.text}
      </Text>
      <View role="radiogroup" className="gap-2">
        {options.map((option) => (
          <OptionRow
            key={option}
            option={{ id: option, label: option }}
            multi={false}
            picked={!own && picked === option}
            disabled={say.pending}
            onPress={() => {
              setPicked(option);
              say.setDraft('');
            }}
          />
        ))}
        <Input
          value={say.draft}
          onChangeText={say.setDraft}
          editable={!say.pending}
          maxLength={max}
          placeholder={options.length ? 'Or type your own answer' : 'Your answer'}
          accessibilityLabel={options.length ? 'Or type your own answer' : 'Your answer'}
        />
      </View>
    </DockCard>
  );
}
