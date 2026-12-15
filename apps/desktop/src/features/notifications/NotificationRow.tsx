import type { InboxFix, InboxItem } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import {
  CircleAlert,
  CircleCheck,
  FolderGit2,
  Info,
  ShieldCheck,
  TriangleAlert,
  X,
} from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { Muted } from '@/components/Muted';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { GateOptions } from '@/features/tasks/GateOptions';
import { LimitBar } from '@/features/usage/LimitBar';
import { percentText } from '@/features/usage/percentShown';
import { useCommand } from '@/lib/useCommand';
import { cn } from '@/lib/utils';
import { ReleaseNotesPanel } from './ReleaseNotesPanel';

/** What each Doctor fix's button says. */
const FIX_LABEL: Record<InboxFix, string> = {
  'hooks install': 'Enable hooks',
  'hooks update': 'Update hooks',
  'vault init': 'Set up vault',
};

const ICON = {
  'input-required': [CircleAlert, 'text-state-waiting'],
  doctor: [CircleAlert, 'text-state-waiting'],
  automation: [CircleAlert, 'text-state-waiting'],
  gate: [CircleAlert, 'text-state-waiting'],
  finished: [CircleCheck, 'text-state-idle'],
  subagent: [Info, 'text-muted-foreground'],
  release: [Info, 'text-state-working'],
  coordinator: [ShieldCheck, 'text-muted-foreground'],
  limit: [TriangleAlert, 'text-state-waiting'],
  cleanup: [FolderGit2, 'text-muted-foreground'],
} as const;

const PILL =
  'rounded-full bg-accent px-3 py-1 text-xs font-medium hover:bg-accent/70 disabled:opacity-50';

/**
 * One notice: what happened, why it matters, and the action that resolves it. A release notice
 * expands in place to its notes instead, which marks it read.
 */
export function NotificationRow(props: {
  item: InboxItem;
  busy: boolean;
  onOpen: (item: InboxItem) => void;
  onRead: (item: InboxItem) => void;
  onFix: (fix: InboxFix) => void;
  onClear: (item: InboxItem) => void;
  /** After a gate option was picked: the refused resolve's reason, if any. */
  onGateDone: (refused?: string) => Promise<unknown>;
}) {
  const { item } = props;
  const [Icon, tone] = ICON[item.kind];
  return (
    <li
      data-testid="inbox-item"
      className={cn(
        'group flex gap-3 border-b px-4 py-3 last:border-b-0',
        !item.read && 'bg-accent/20',
      )}
    >
      <Icon aria-hidden className={cn('mt-0.5 size-4 shrink-0', tone)} />
      <div className="min-w-0 flex-1 space-y-1">
        {item.kind === 'release' ? (
          <ReleaseNotesPanel
            title={item.title}
            notes={item.notes}
            onExpand={() => props.onRead(item)}
          />
        ) : (
          <>
            <button
              type="button"
              className="block w-full text-left text-sm font-semibold hover:underline"
              onClick={() => props.onOpen(item)}
            >
              {item.title}
            </button>
            <Muted size="xs" className={cn(item.kind === 'cleanup' && 'font-mono')}>
              {item.detail ?? item.sessionTitle ?? ''}
            </Muted>
          </>
        )}
        {item.kind === 'doctor' && (
          <div className="flex flex-wrap gap-2 pt-1">
            {item.fix && (
              <button
                type="button"
                className={PILL}
                disabled={props.busy}
                onClick={() => item.fix && props.onFix(item.fix)}
              >
                {FIX_LABEL[item.fix]}
              </button>
            )}
            <button type="button" className={PILL} onClick={() => props.onOpen(item)}>
              Open Doctor
            </button>
          </div>
        )}
        {item.gate && <GateOptions gate={item.gate} onDone={props.onGateDone} />}
        {item.kind === 'limit' && <LimitNotice item={item} onOpen={() => props.onOpen(item)} />}
        {item.kind === 'cleanup' && <CleanupSettingsPill />}
        {item.kind === 'automation' && (
          <button type="button" className={PILL} onClick={() => props.onOpen(item)}>
            Review automation
          </button>
        )}
      </div>
      <div className="flex shrink-0 flex-col items-end gap-1">
        <time dateTime={item.at} className="text-xs text-muted-foreground">
          {timeAgo(item.at, Date.now())}
        </time>
        <IconButton
          label={`Clear ${item.title}`}
          icon={X}
          size="icon-xs"
          className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
          onClick={() => props.onClear(item)}
        />
      </div>
    </li>
  );
}

/** A cleanup notice's way to the setting that ran it. */
function CleanupSettingsPill() {
  const openSettings = useOpenSettings();
  return (
    <button
      type="button"
      className={PILL}
      disabled={!openSettings}
      onClick={() => openSettings?.('git')}
    >
      Cleanup settings
    </button>
  );
}

/** A plan limit notice's bar, Open Usage, and whether sessions continue after the reset (#1315). */
function LimitNotice(props: { item: InboxItem; onOpen: () => void }) {
  const openSettings = useOpenSettings();
  const config = useCommand('config.get');
  const percent = props.item.percent ?? 0;
  return (
    <div className="space-y-2 pt-1">
      <LimitBar percent={percent} aria-label={percentText(percent, 'used')} className="h-1.5" />
      <div className="flex flex-wrap items-center gap-3">
        <button type="button" className={PILL} onClick={props.onOpen}>
          Open Usage
        </button>
        {config.data && (
          <button
            type="button"
            className="text-xs text-muted-foreground hover:text-foreground hover:underline disabled:no-underline"
            disabled={!openSettings}
            onClick={() => openSettings?.('sessions')}
          >
            Continue after reset: {config.data.sessions.continueAfterLimit ? 'on' : 'off'}
          </button>
        )}
      </div>
    </div>
  );
}
