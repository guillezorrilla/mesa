import { Switch } from '@/components/ui/switch';
import { Held } from '../SetBy';
import { useSettings } from '../useSettings';

/** A switch saved to `path` as soon as it flips. */
export function ToggleField(props: { id: string; path: string; checked: boolean }) {
  const { acting, save } = useSettings();
  return (
    <Held id={props.id} path={props.path} value={props.checked ? 'On' : 'Off'}>
      <Switch
        id={props.id}
        checked={props.checked}
        disabled={acting}
        onCheckedChange={(checked) => save(props.path, checked)}
      />
    </Held>
  );
}
