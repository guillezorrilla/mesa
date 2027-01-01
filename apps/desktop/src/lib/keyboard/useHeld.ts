import { useEffect, useEffectEvent, useState } from 'react';
import { holds } from './shortcutKeys';

/** Whether the modifiers of `shortcut`, and no others, are held now; never for an unset one. */
export function useHeld(shortcut: string) {
  const [held, setHeld] = useState(false);
  const look = useEffectEvent((event: KeyboardEvent) =>
    setHeld(shortcut !== '' && holds(event, shortcut)),
  );
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => look(event);
    // Let go in another app, a modifier's release never comes here.
    const gone = () => setHeld(false);
    window.addEventListener('keydown', onKey);
    window.addEventListener('keyup', onKey);
    window.addEventListener('blur', gone);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('keyup', onKey);
      window.removeEventListener('blur', gone);
    };
  }, []);
  return held;
}
