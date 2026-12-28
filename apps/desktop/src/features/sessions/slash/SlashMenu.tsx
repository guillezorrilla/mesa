import type { SlashCommand } from '@mesa/core';
import { invocation } from '@mesa/core/browser';
import { ComposerMenu } from '../chat/composer/ComposerMenu';
import type { SlashGroup } from './slashMatches';

/** The slash menu above the composer. */
export function SlashMenu(props: {
  groups: SlashGroup[];
  active: SlashCommand | undefined;
  onPick: (command: SlashCommand) => void;
}) {
  return (
    <ComposerMenu
      {...props}
      label="Slash commands"
      className="max-h-[min(24rem,45vh)] max-w-3xl"
      disabled={(c) => Boolean(c.terminalOnly)}
      keyOf={(c) => `${c.source}:${c.name}`}
    >
      {(c) => (
        <div className="min-w-0 flex-1 space-y-0.5 wrap-anywhere">
          <div className="flex flex-wrap items-baseline gap-x-2">
            <span className="font-mono font-medium">{invocation(c.name)}</span>
            {c.argumentHint && <span className="text-muted-foreground">{c.argumentHint}</span>}
          </div>
          {c.description && <p className="leading-snug text-muted-foreground">{c.description}</p>}
        </div>
      )}
    </ComposerMenu>
  );
}
