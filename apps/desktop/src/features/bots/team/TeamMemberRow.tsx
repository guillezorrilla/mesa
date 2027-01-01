import type { TeamMember } from '@mesa/core';
import { agentLabel } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import { MODES } from '../edit/modes';

/** The name of a role, as its row and its way back in say it. */
export const roleLabel = (role: string) => role.charAt(0).toUpperCase() + role.slice(1);

/** One bot of a new team: its name, what it does, and what it runs on and may do. */
export function TeamMemberRow(props: {
  member: TeamMember;
  /** What the person typed for its name. */
  typed?: string;
  onRename: (name: string) => void;
  /** None for one the team cannot do without. */
  onRemove?: () => void;
}) {
  const { member, onRemove } = props;
  const mode = MODES.find(([mode]) => mode === member.permissionMode)?.[1];
  const workers = member.readOnly
    ? 'no workers'
    : `up to ${member.maxWorkers} ${member.maxWorkers === 1 ? 'worker' : 'workers'}`;
  return (
    <li data-testid={`team-${member.role}`} className="flex items-start gap-3 py-2.5">
      <BotAvatar avatar={member.avatar} size={32} />
      <div className="min-w-0 flex-1 space-y-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <span className="w-20 shrink-0 font-medium text-sm">{roleLabel(member.role)}</span>
          <Input
            aria-label={`Name of the ${member.role}`}
            className="h-7 w-44 text-[13px]"
            value={props.typed ?? botLabel(member.name)}
            onChange={({ target }) => props.onRename(target.value)}
          />
        </div>
        <p className="text-[13px]">{member.does}</p>
        {member.problem ? (
          <ErrorLine>{member.problem}</ErrorLine>
        ) : (
          <Muted size="xs">
            {agentLabel(member.agent ?? '')}, {member.model ?? 'its default model'} · {mode} ·{' '}
            {workers}
            {member.budgetUsdPerWeek ? ` · $${member.budgetUsdPerWeek} a week` : ''}
          </Muted>
        )}
      </div>
      {onRemove && (
        <IconButton
          label={`Leave out the ${member.role}`}
          icon={X}
          size="icon-xs"
          onClick={onRemove}
        />
      )}
    </li>
  );
}
