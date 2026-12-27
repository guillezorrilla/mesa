import Folder from 'lucide-react-native/icons/folder';
import ListFilter from 'lucide-react-native/icons/list-filter';
import { View } from 'react-native';
import { type PickerChoice, SheetPicker } from '@/components/SheetPicker';

export type Selection = {
  choices: readonly PickerChoice[];
  value: string;
  onChange: (value: string) => void;
};

export function WorkFilters({
  project,
  filter,
}: {
  project: Selection;
  filter: Selection & { label: string };
}) {
  return (
    <View className="mx-4 mt-1 flex-row items-center justify-between gap-3">
      <SheetPicker
        label="Project"
        icon={Folder}
        variant="primary"
        searchLabel="Find a project"
        {...project}
      />
      {filter.choices.length ? (
        <SheetPicker icon={ListFilter} variant="filter" {...filter} />
      ) : null}
    </View>
  );
}
