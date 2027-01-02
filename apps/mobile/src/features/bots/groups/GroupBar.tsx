import type { PhoneGroup } from '@mesa/core/phone';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { useState } from 'react';
import { Pressable, ScrollView, View } from 'react-native';
import { StateMarks } from '@/components/StateMarks';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { memberTarget } from '../botRows';
import { TargetRow } from '../TargetRow';
import { crewLine, memberLook } from './groupLook';
import { useGroupStop } from './useGroupStop';

/** A group's bots under its title: one line of who works, which opens each with what it is on, and Stop. */
export function GroupBar({
  group,
  mac,
  onChange,
}: {
  group: PhoneGroup;
  mac: string;
  onChange: () => void;
}) {
  const [open, setOpen] = useState(false);
  const { pending, stop } = useGroupStop(group, onChange);
  const { words, needsYou } = crewLine(group);
  return (
    // Under the keyboard its bots give way, so the message box stays in view.
    <View className="shrink border-b border-border bg-card">
      <View className="flex-row items-center">
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`Its bots: ${words}`}
          accessibilityState={{ expanded: open }}
          onPress={() => setOpen(!open)}
          className="min-h-12 flex-1 flex-row items-center gap-3 px-4 active:bg-accent"
        >
          <StateMarks
            marks={group.members.map((member) => ({
              id: member.name,
              color: memberLook(member).color,
            }))}
          />
          <Text
            numberOfLines={1}
            variant="muted"
            className={cn('flex-1', needsYou && 'font-medium text-state-waiting')}
          >
            {words}
          </Text>
          <Icon as={open ? ChevronDown : ChevronRight} className="size-4 text-muted-foreground" />
        </Pressable>
        {group.open ? (
          <Button size="sm" variant="outline" className="mr-4" disabled={pending} onPress={stop}>
            <Text>{pending ? 'Stopping...' : 'Stop'}</Text>
          </Button>
        ) : null}
      </View>
      {open ? (
        <ScrollView className="shrink grow-0" keyboardShouldPersistTaps="handled">
          {group.members.map((member) => {
            const { words: does, color, name } = memberLook(member);
            return (
              <TargetRow
                key={member.name}
                color={color}
                title={name}
                detail={does}
                target={memberTarget(mac, member)}
              />
            );
          })}
        </ScrollView>
      ) : null}
    </View>
  );
}
