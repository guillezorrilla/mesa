import { View } from 'react-native';
import { StateDot } from './StateDot';

/** A crew's states side by side, a dot each in its stateColor class; the words beside them say the counts. */
export function StateMarks({ marks }: { marks: { id: string; color: string }[] }) {
  return (
    <View className="max-w-1/2 flex-row flex-wrap items-center gap-1.5">
      {marks.map((mark) => (
        <StateDot key={mark.id} color={mark.color} />
      ))}
    </View>
  );
}
