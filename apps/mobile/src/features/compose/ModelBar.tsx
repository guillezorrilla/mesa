import { effortLabel, modelChoiceLabel } from '@mesa/core/phone';
import Brain from 'lucide-react-native/icons/brain';
import Cpu from 'lucide-react-native/icons/cpu';
import { Alert, View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { SheetPicker } from '@/components/SheetPicker';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import type { useModelSettings } from './useModelSettings';

/** Only the model and effort choices the running agent offers. */
export function ModelBar({
  settings,
  idleSince,
}: {
  idleSince?: string;
  settings: ReturnType<typeof useModelSettings>;
}) {
  const { result, error, ask, pending } = settings;
  if (pending) return <BusyLine label="Checking model..." />;
  if (error)
    return (
      <View className="flex-row items-center gap-2">
        <Text variant="muted" accessibilityRole="alert" className="flex-1">
          {error}
        </Text>
        <Button size="sm" variant="secondary" onPress={() => ask()}>
          <Text>Refresh</Text>
        </Button>
      </View>
    );
  if (!result) return null;
  const { model, effortQueued, models, efforts } = result;
  function pick(value?: string) {
    if (!value || value === model || !result) return;
    if (!result.terminal) return ask({ model: value });
    if (!idleSince)
      return Alert.alert('Wait for the agent to finish', 'You can change the model between turns.');
    Alert.alert(
      `Resume with ${modelChoiceLabel(result, value)}?`,
      "Mesa will restart the agent in this conversation with the new model's default effort. Unsent text in the Mac terminal will be lost.",
      [
        { text: 'Cancel', style: 'cancel' },
        {
          text: 'Restart agent',
          style: 'destructive',
          onPress: () => ask({ model: value, since: idleSince }),
        },
      ],
    );
  }
  const effort = effortQueued ?? result.effort;
  return (
    <View className="flex-row items-center gap-2">
      {models.length ? (
        <SheetPicker
          label="Model"
          icon={Cpu}
          choices={models.map((value) => ({ value, label: modelChoiceLabel(result, value) }))}
          value={model}
          placeholder={model ? modelChoiceLabel(result, model) : 'Model'}
          searchLabel={models.length > 8 ? 'Find a model' : undefined}
          onChange={pick}
        />
      ) : null}
      {result.terminal ? (
        <Text variant="muted" className="text-xs">
          Terminal
        </Text>
      ) : null}
      {efforts.length ? (
        <SheetPicker
          label="Effort"
          icon={Brain}
          choices={efforts.map((value) => ({ value, label: effortLabel(value) }))}
          value={effort}
          placeholder={effort ? effortLabel(effort) : 'Effort'}
          onChange={(value) => {
            if (value && value !== effort) ask({ effort: value });
          }}
        />
      ) : null}
      {effortQueued ? <Text className="text-xs text-muted-foreground">Next turn</Text> : null}
    </View>
  );
}
