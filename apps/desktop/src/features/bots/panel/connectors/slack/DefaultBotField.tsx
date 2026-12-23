import { ChevronDown } from 'lucide-react';
import { PickMenu } from '@/components/controls/PickMenu';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { BotAvatar } from '../../../avatar/BotAvatar';
import { botLabel } from '../../../botName';
import { useBotsContext } from '../../../useBots';

/** The bot asked when a mention names none, with its picker. */
export function DefaultBotField(props: {
  of: string | undefined;
  disabled: boolean;
  onPick: (name: string) => unknown;
}) {
  const bots = useBotsContext()?.bots ?? [];
  const picked = bots.find(({ name }) => name === props.of);
  return (
    <div className="flex items-center justify-between gap-3">
      <Muted size="xs">When no bot is named</Muted>
      <PickMenu
        label="The bot asked when none is named"
        search="Find a bot"
        empty="No bot by that name"
        items={bots.map(({ name }) => ({ value: name, name: botLabel(name) }))}
        picked={props.of ? [props.of] : []}
        onPick={props.onPick}
        trigger={
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={props.disabled}
            aria-label={`When no bot is named: ${props.of ? botLabel(props.of) : 'nobody'}`}
          >
            {picked && <BotAvatar avatar={picked.avatar} size={16} />}
            {props.of ? botLabel(props.of) : 'Pick a bot'}
            <ChevronDown aria-hidden className="text-muted-foreground" />
          </Button>
        }
      />
    </div>
  );
}
