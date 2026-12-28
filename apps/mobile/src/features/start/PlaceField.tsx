import GitBranch from 'lucide-react-native/icons/git-branch';
import { View } from 'react-native';
import { SheetPicker } from '@/components/SheetPicker';
import { Input } from '@/components/ui/input';
import { Separator } from '@/components/ui/separator';
import { PLACE_CHOICES, type StartForm } from './startForm';
import { WorktreePicker } from './WorktreePicker';

/** Where it runs: the checkout, a new worktree on a branch, or a worktree that exists. */
export function PlaceField({
  form,
  onChange,
}: {
  form: StartForm;
  onChange: (patch: Partial<StartForm>) => void;
}) {
  return (
    <>
      <SheetPicker
        variant="row"
        icon={GitBranch}
        label="Where"
        choices={PLACE_CHOICES}
        value={form.place}
        onChange={(place) => onChange({ place })}
      />
      {form.place === 'worktree' ? (
        <View className="px-4 pb-3">
          <Input
            value={form.branch}
            onChangeText={(branch) => onChange({ branch })}
            placeholder="Branch (optional)"
            accessibilityLabel="Branch"
            autoCapitalize="none"
            autoCorrect={false}
            className="rounded-xl bg-card font-mono shadow-none"
          />
        </View>
      ) : null}
      {form.place === 'existing' && form.project ? (
        <>
          <Separator className="ml-4 w-auto" />
          <WorktreePicker
            key={form.project}
            project={form.project}
            value={form.checkout}
            onChange={(checkout) => onChange({ checkout })}
          />
        </>
      ) : null}
    </>
  );
}
