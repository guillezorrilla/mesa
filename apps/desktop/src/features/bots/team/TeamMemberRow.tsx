import type { TeamMember } from '@mesa/core';
import { upperFirst } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';

/** The name of a role, as its row and its way back in say it. */
export const roleLabel = (role: string) => role.charAt(0).toUpperCase() + role.slice(1);

/** The role of a bot called `name`; none when its name says it already. */
export const roleBeside = (role: string | undefined, name: string) =>
  role && roleLabel(role) !== botLabel(name) ? roleLabel(role) : undefined;

/** One bot of a new team: its picture and name, what it does, and the agent and model it runs on. */
export function TeamMemberRow(props: {
  member: TeamMember;
  /** What the person typed for its name. */
  typed?: string;
  /** What the person picked for it to run on. */
  picked?: RunsWith;
  onPick: (runsWith: RunsWith) => void;
  onRename: (name: string) => void;
  /** None for one the team cannot do without. */
  onRemove?: () => void;
}) {
  const { member, onRemove } = props;
  const role = roleBeside(member.role, props.typed ?? member.name);
  return (
    <li
      data-testid={`team-${member.role}`}
      className="flex flex-wrap items-center gap-x-3 gap-y-2 py-3 pr-2 pl-4"
    >
      <BotAvatar avatar={member.avatar} size={32} />
      <div className="min-w-52 flex-1">
        <Input
          aria-label={`Name of the ${member.role}`}
          className="-ml-2 h-7 w-full max-w-60 border-transparent bg-transparent px-2 font-medium text-sm shadow-none hover:border-input dark:bg-transparent"
          value={props.typed ?? botLabel(member.name)}
          onChange={({ target }) => props.onRename(target.value)}
        />
        <Muted size="xs">
          {role
            ? `${role}: ${member.does.charAt(0).toLowerCase()}${member.does.slice(1)}`
            : upperFirst(member.does)}
        </Muted>
        {member.problem && <ErrorLine>{member.problem}</ErrorLine>}
      </div>
      <div className="w-60 min-w-0">
        <ModelField
          id={`team-${member.role}-agent`}
          framed
          compact
          agents
          label={`Agent and model of the ${member.role}`}
          value={props.picked ?? { agent: member.agent, model: '' }}
          onChange={props.onPick}
        />
      </div>
      <div className="size-7">
        {onRemove && (
          <IconButton
            label={`Leave out the ${member.role}`}
            icon={X}
            size="icon-sm"
            onClick={onRemove}
          />
        )}
      </div>
    </li>
  );
}
