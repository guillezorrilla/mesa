import type { Bot, BotGroup } from '@mesa/core';
import { Crown, Plus, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { ModelField } from '@/features/models/ModelField';
import { useChange } from '@/lib/calls/useChange';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import { roleBeside } from '../../team/TeamMemberRow';
import type { Bots } from '../../useBots';
import { FEWEST, MOST } from '../limits';

/** Who is in the group: each one's agent and model, who leads, who leaves and who joins. */
export function MemberSettings(props: {
  group: BotGroup;
  bots: Bots;
  acting: boolean;
  onSet: (key: 'members' | 'lead', value: string) => Promise<void>;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots, acting, onSet } = props;
  const members = group.members.flatMap((name) => bots.named(name) ?? []);
  const others = (bots.bots ?? []).filter(({ name }) => !group.members.includes(name));
  const keep = (names: readonly string[]) => void onSet('members', names.join(','));
  return (
    <section aria-label="Members" className="space-y-2">
      <h4 className="font-medium">Members</h4>
      <ul className="divide-y rounded-lg border bg-card/60">
        {members.map((bot) => (
          <Member
            key={bot.id}
            bot={bot}
            role={group.roles[bot.name]}
            leads={group.lead === bot.name}
            acting={acting}
            onLead={() => void onSet('lead', bot.name)}
            onRemove={
              members.length > FEWEST
                ? () => keep(group.members.filter((name) => name !== bot.name))
                : undefined
            }
            onSettings={() => bots.openDialog({ kind: 'settings', id: bot.id })}
            onChanged={props.onChanged}
          />
        ))}
      </ul>
      {members.length < MOST && others.length > 0 && (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline" size="sm" disabled={acting}>
              <Plus aria-hidden /> Add a bot
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="max-h-72">
            {others.map((bot) => (
              <DropdownMenuItem key={bot.id} onSelect={() => keep([...group.members, bot.name])}>
                <BotAvatar avatar={bot.avatar} size={16} />
                <span className="truncate">{botLabel(bot.name)}</span>
                <Muted size="xs" className="ml-auto pl-3">
                  {bot.project ?? 'General'}
                </Muted>
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      <Muted size="xs">
        {FEWEST} to {MOST} bots. A new agent or model starts with the bot's next chat.
      </Muted>
    </section>
  );
}

function Member(props: {
  bot: Bot;
  role?: string;
  leads: boolean;
  acting: boolean;
  onLead: () => void;
  /** None when the group cannot do without it. */
  onRemove?: () => void;
  onSettings: () => void;
  onChanged: () => Promise<unknown>;
}) {
  const { bot, role, leads } = props;
  const label = botLabel(bot.name);
  const does = leads ? 'Leads, and gives the final answer' : roleBeside(role, bot.name);
  const { change } = useChange(props.onChanged);
  return (
    <li className="space-y-2 p-3">
      <div className="flex items-center gap-3">
        <BotAvatar avatar={bot.avatar} size={32} />
        <div className="min-w-0 flex-1">
          <button
            type="button"
            title={`${label}'s own settings`}
            className="block max-w-full truncate rounded font-medium hover:underline focus-visible:outline-2 focus-visible:outline-ring"
            onClick={props.onSettings}
          >
            {label}
          </button>
          {does && <Muted size="xs">{does}</Muted>}
        </div>
        {!leads && (
          <IconButton
            label={`Make ${label} the lead`}
            icon={Crown}
            disabled={props.acting}
            onClick={props.onLead}
          />
        )}
        {props.onRemove && (
          <IconButton
            label={`Take ${label} out`}
            icon={X}
            disabled={props.acting}
            onClick={props.onRemove}
          />
        )}
      </div>
      <ModelField
        id={`member-${bot.name}-agent`}
        framed
        compact
        agents
        label={`Agent and model of ${label}`}
        value={{ agent: bot.agent, model: bot.model ?? '' }}
        onChange={({ agent, model }) =>
          void change('bots.set', {
            name: bot.name,
            change:
              agent === bot.agent
                ? [['model', model]]
                : // The models and efforts are the agent's own.
                  [
                    ['agent', agent],
                    ['model', model],
                    ['effort', ''],
                    ['workerModel', ''],
                    ['workerEffort', ''],
                  ],
          })
        }
      />
    </li>
  );
}
