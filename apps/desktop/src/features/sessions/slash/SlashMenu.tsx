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
      disabled={(c) => Boolean(c.terminalOnly)}
      keyOf={(c) => `${c.source}:${c.name}`}
    >
      {(c) => (
        <>
          <span className="font-mono">{invocation(c.name)}</span>
          {c.argumentHint && <span className="text-muted-foreground">{c.argumentHint}</span>}
          <span className="ml-auto truncate text-muted-foreground">{c.description}</span>
        </>
      )}
    </ComposerMenu>
  );
}
