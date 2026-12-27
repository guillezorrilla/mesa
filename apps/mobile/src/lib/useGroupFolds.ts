import { useState } from 'react';
import { groupPicks } from './groupPicks';

export function useGroupFolds(criteria: object) {
  const [last, setPicked] = useState(() => groupPicks(criteria));
  const picked = groupPicks(criteria, last);
  if (picked !== last) setPicked(picked);
  return (id: string, scope: 'found' | 'normal', defaultOpen: boolean) => {
    const open = picked[scope].get(id) ?? defaultOpen;
    const onToggle = () => setPicked({ ...picked, [scope]: new Map(picked[scope]).set(id, !open) });
    return { open, onToggle };
  };
}
