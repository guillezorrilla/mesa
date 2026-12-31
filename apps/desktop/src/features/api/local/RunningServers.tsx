import { Radio } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { LocalKind } from './localServer';
import { useLocalServer } from './useLocalServer';

const names = { mock: 'Mock server on', capture: 'Capture on' };

/** Says that a local server still runs, and opens it. */
export function RunningServers({ open }: { open: (kind: LocalKind) => void }) {
  const running = { mock: useLocalServer('mock').state, capture: useLocalServer('capture').state };
  return (['mock', 'capture'] as const)
    .filter((kind) => running[kind] !== 'stopped')
    .map((kind) => (
      <Button key={kind} size="sm" variant="outline" onClick={() => open(kind)}>
        <Radio aria-hidden />
        {names[kind]}
      </Button>
    ));
}
