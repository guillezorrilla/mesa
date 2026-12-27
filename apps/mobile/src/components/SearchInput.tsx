import { Input } from '@/components/ui/input';

export function SearchInput({
  label,
  value,
  onChange,
  autoFocus,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  autoFocus?: boolean;
}) {
  return (
    <Input
      autoFocus={autoFocus}
      accessibilityLabel={label}
      placeholder={label}
      value={value}
      onChangeText={onChange}
      className="bg-muted"
      clearButtonMode="while-editing"
      autoCapitalize="none"
      autoCorrect={false}
      returnKeyType="search"
    />
  );
}
