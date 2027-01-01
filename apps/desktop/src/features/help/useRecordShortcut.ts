import type { Shortcuts } from '@mesa/core';
import { bindingFor, boundKeys, shortcutFromKeys } from '@mesa/core/browser';
import { type KeyboardEvent, useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { CUSTOM, FIXED } from './shortcutNames';

/** Records the next combination for the shortcut `name`, refused if invalid or taken, and saves it. */
export function useRecordShortcut(props: {
  name: keyof Shortcuts;
  shortcuts: Shortcuts;
  onRecording: (on: boolean) => void;
  onChanged: () => void;
}) {
  const [error, setError] = useState('');
  const run = useRun();
  const { acting, act } = useAct();
  const record = (event: KeyboardEvent) => {
    // Escape is the dialog's (onEscapeKeyDown), which cancels the recording.
    if (event.key === 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    if (['Meta', 'Control', 'Shift', 'Alt'].includes(event.key)) return;
    const keys = shortcutFromKeys(event);
    if (!keys) return setError('Use Mod plus a letter or digit; common window keys are reserved.');
    const value = bindingFor(props.name, keys);
    if (!value) return setError('Use Mod plus any digit from 1 to 9; it then works with each.');
    const takes = boundKeys(props.name, value);
    const taken =
      CUSTOM.find(
        ({ key }) =>
          key !== props.name &&
          boundKeys(key, props.shortcuts[key]).some((each) => takes.includes(each)),
      )?.label ?? FIXED.find(([, shortcut]) => takes.includes(shortcut))?.[0];
    if (taken) return setError(`Already used by ${taken}.`);
    props.onRecording(false);
    setError('');
    if (value === props.shortcuts[props.name]) return;
    void act(async () => {
      const result = await run('config.set', { path: `shortcuts.${props.name}`, value });
      if (!result) return undefined;
      props.onChanged();
      return warningOf(result);
    });
  };
  return {
    error,
    acting,
    record,
    start: () => {
      setError('');
      props.onRecording(true);
    },
  };
}
