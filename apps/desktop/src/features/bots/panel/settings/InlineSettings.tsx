import type { LucideIcon } from 'lucide-react';
import { Bell, BellOff, CircleDollarSign, GitBranch, Hourglass, List } from 'lucide-react';
import type { ComponentProps } from 'react';
import { Switch } from '@/components/ui/switch';
import { SettingLine } from '../../edit/SettingLine';
import type { BotDraft } from '../../edit/useBotChange';
import type { SettingsWork } from './BotSettings';
import { SavedInput } from './SavedInput';

type RowProps = { work: SettingsWork; draft: BotDraft };

/** A setting of one switch or one value, changed in the list itself: no page to open. */
const Row = ({
  icon: Icon,
  ...line
}: { icon: LucideIcon } & ComponentProps<typeof SettingLine>) => (
  <li className="flex gap-2.5 py-1.5">
    <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
    <div className="min-w-0 flex-1">
      <SettingLine {...line} />
    </div>
  </li>
);

export function BudgetRow({ work, draft }: RowProps) {
  return (
    <Row
      icon={CircleDollarSign}
      label="Weekly budget"
      htmlFor="bot-budget"
      hint="In dollars, estimated. Past it, what it does by itself stops. 0 is no budget."
      waits={draft.waits('budgetUsdPerWeek')}
      control={
        <SavedInput
          id="bot-budget"
          type="number"
          min={0}
          step="any"
          className="h-8 w-20"
          saved={String(work.detail.budgetUsdPerWeek)}
          onSave={(budgetUsdPerWeek) => draft.edit({ budgetUsdPerWeek })}
          onRevert={draft.forgive}
        />
      }
    />
  );
}

export function StaleRow({ work, draft }: RowProps) {
  return (
    <Row
      icon={Hourglass}
      label="Mark items as stale after"
      htmlFor="bot-stale-days"
      hint="In days without a change. It is only a mark: nothing closes by itself. 0 is never."
      control={
        <SavedInput
          id="bot-stale-days"
          type="number"
          min={0}
          max={365}
          className="h-8 w-20"
          saved={String(work.detail.staleDays)}
          onSave={(staleDays) => draft.edit({ staleDays })}
          onRevert={draft.forgive}
        />
      }
    />
  );
}

export function BranchRow({ work, draft }: RowProps) {
  const { branchPrefix, name } = work.detail;
  return (
    <Row
      icon={GitBranch}
      label="Branch prefix"
      htmlFor="bot-branch-prefix"
      hint={`Its branch is ${branchPrefix}${name}`}
      waits={draft.waits('branchPrefix')}
      control={
        <SavedInput
          id="bot-branch-prefix"
          className="h-8 w-32"
          saved={branchPrefix}
          onSave={(next) => draft.edit({ branchPrefix: next })}
          onRevert={draft.forgive}
        />
      }
    />
  );
}

export function SessionsRow({ draft }: RowProps) {
  return (
    <Row
      icon={List}
      label="Show in the Sessions list"
      htmlFor="bot-show-in-sessions"
      hint="Its sessions also appear under their project."
      waits={draft.waits('showInSessions')}
      control={
        <Switch
          id="bot-show-in-sessions"
          checked={draft.words.showInSessions === 'true'}
          onCheckedChange={(on) => draft.edit({ showInSessions: String(on) })}
        />
      }
    />
  );
}

export function NotificationsRow({ draft }: RowProps) {
  const on = draft.words.muted !== 'true';
  return (
    <Row
      icon={on ? Bell : BellOff}
      label="Notifications"
      htmlFor="bot-notifications"
      hint="Banners, sounds and phone pushes. With them off, what is new still shows as unread."
      control={
        <Switch
          id="bot-notifications"
          checked={on}
          onCheckedChange={(next) => draft.edit({ muted: String(!next) })}
        />
      }
    />
  );
}
