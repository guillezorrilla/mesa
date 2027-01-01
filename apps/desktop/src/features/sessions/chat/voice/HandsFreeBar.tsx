import { Loader, Mic, MousePointerClick, Volume2 } from 'lucide-react';
import { use } from 'react';
import { Kbd } from '@/components/text/Kbd';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { VoiceContext } from './useChatVoice';
import type { HandsFree } from './useHandsFree';

const ICON = {
  listening: Mic,
  waiting: Loader,
  speaking: Volume2,
  held: MousePointerClick,
  blocked: MousePointerClick,
};

const words = ({ phase, heard }: HandsFree) => {
  if (phase === 'listening') {
    if (heard === undefined) return 'Starting the microphone...';
    return heard || 'Listening. Pause to send.';
  }
  return {
    waiting: 'Waiting for the reply. The microphone is off.',
    speaking: 'Reading the reply. The microphone is off.',
    held: 'Press Send to send this, or clear it to go on.',
    blocked: 'Answer above with a click to go on.',
  }[phase];
};

/** Says that hands-free is on and what it does now, above the message box, with its way out. */
export function HandsFreeBar() {
  const voice = use(VoiceContext);
  if (!voice?.handsFree.on) return null;
  const { handsFree, reader } = voice;
  const { phase } = handsFree;
  const Icon = ICON[phase];
  return (
    <section
      aria-label="Hands-free"
      className="flex min-w-0 items-center gap-2.5 rounded-xl border border-ring bg-card px-3 py-2 text-sm"
    >
      <Icon
        aria-hidden
        className={cn(
          'size-4 shrink-0',
          phase === 'listening' ? 'text-state-failed' : 'text-muted-foreground',
        )}
      />
      <span className="shrink-0 font-medium">Hands-free</span>
      <span
        role="status"
        className={cn('min-w-0 flex-1 truncate', !handsFree.heard && 'text-muted-foreground')}
      >
        {words(handsFree)}
      </span>
      {phase === 'speaking' && (
        <Button size="xs" variant="ghost" onClick={reader.stop}>
          Skip
        </Button>
      )}
      <Button size="xs" variant="outline" onClick={handsFree.end}>
        End <Kbd>Esc</Kbd>
      </Button>
    </section>
  );
}
