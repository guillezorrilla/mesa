import { View } from 'react-native';
import { Chip } from '@/components/Chip';

/**
 * One chip per choice, wrapping onto more lines as needed, the chosen one filled; a press picks it,
 * with selection feedback when the choice changes, as iOS's segmented control gives.
 */
export function ChoiceChips<T extends string>({
  label,
  choices,
  value,
  disabled,
  onChange,
}: {
  /** What is being chosen, for VoiceOver. */
  label: string;
  choices: readonly (readonly [T, string])[];
  /** Several when something else than a press chose them. */
  value: T | readonly T[] | undefined;
  /** Whether a press would change nothing now. */
  disabled?: boolean;
  onChange: (value: T) => void;
}) {
  const chosen = (choice: T) => (Array.isArray(value) ? value.includes(choice) : choice === value);
  return (
    <View accessibilityLabel={label} className="flex-row flex-wrap gap-2">
      {choices.map(([choice, words]) => (
        <Chip
          key={choice}
          label={words}
          selected={chosen(choice)}
          changes={!chosen(choice)}
          disabled={disabled}
          onPress={() => onChange(choice)}
        />
      ))}
    </View>
  );
}
