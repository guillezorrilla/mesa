import type { InboxItem } from '@mesa/core';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { LimitBar } from '@/features/usage/limits/LimitBar';
import { percentText } from '@/features/usage/limits/percentShown';
import { useCommand } from '@/lib/calls/useCommand';
import { NoticeButton } from './NoticeButton';

/** A plan limit notice's bar, Open Usage, and whether sessions continue after the reset (#1315). */
export function LimitNotice(props: { item: InboxItem; onOpen: () => void }) {
  const openSettings = useOpenSettings();
  const config = useCommand('config.get');
  const percent = props.item.percent ?? 0;
  return (
    <div className="space-y-2 pt-1">
      <LimitBar percent={percent} aria-label={percentText(percent, 'used')} className="h-1.5" />
      <div className="flex flex-wrap items-center gap-3">
        <NoticeButton onClick={props.onOpen}>Open Usage</NoticeButton>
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
