import type { Bot } from '@mesa/core';
import { ArrowLeft } from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import { RetryState } from '@/components/status/RetryState';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import type { BotWork } from '../useBotWork';
import { PAGE_TITLES, type SettingsView } from './pages';
import { SettingPage } from './SettingPage';
import { SettingsList } from './SettingsList';

/**
 * A bot's settings: a list that shows what each one is now, and the page of the one that was
 * opened. Each change is saved as it is made.
 */
export function BotSettings(props: {
  bots: Bots;
  work: Pick<BotWork, 'bot' | 'detail' | 'refresh'> & { detailFailed?: string };
  view: SettingsView;
  onView: (view: SettingsView) => void;
  /** Leaves the settings; none where a dialog around them closes. */
  onLeave?: () => void;
  /** The page was opened from elsewhere, so Back leaves the settings too. */
  direct?: boolean;
  /** Over the settings: the bots tour. */
  children?: ReactNode;
}) {
  const { bots, work, view, onView, onLeave } = props;
  const { bot, detail } = work;
  const leaves = view === 'all' || (props.direct && onLeave);
  const back = leaves ? onLeave : () => onView('all');
  const to = leaves ? botLabel(bot.name) : 'settings';
  // The title takes the keyboard from the row or the button that is gone, once: a pane that is
  // shown again attaches its refs again.
  const focused = useRef<SettingsView>(undefined);
  const takeFocus = (title: HTMLElement | null) => {
    if (!title || focused.current === view) return;
    focused.current = view;
    title.focus();
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {back && (
        <div className="px-2 pt-2 pb-1">
          <Button
            type="button"
            size="sm"
            variant="ghost"
            className="max-w-full text-muted-foreground"
            onClick={back}
          >
            <ArrowLeft aria-hidden />
            <span className="truncate">Back to {to}</span>
          </Button>
        </div>
      )}
      {props.children}
      <div
        // Each page starts anew, at its top.
        key={view}
        className={cn('min-h-0 flex-1 overflow-y-auto pb-6', !back && 'pt-2', ABOVE_TOAST)}
        data-testid="bot-settings"
      >
        <h2
          ref={takeFocus}
          tabIndex={-1}
          className="px-4 pt-1 pb-2 font-semibold text-base outline-none"
        >
          {view === 'all' ? 'Settings' : PAGE_TITLES[view]}
        </h2>
        {detail ? (
          view === 'all' ? (
            <SettingsList bots={bots} work={{ ...work, detail }} onPage={onView} />
          ) : (
            <SettingPage bots={bots} work={{ ...work, detail }} page={view} onPage={onView} />
          )
        ) : work.detailFailed ? (
          <RetryState message={work.detailFailed} onRetry={() => void work.refresh()} />
        ) : (
          <WorkingState>Reading its settings</WorkingState>
        )}
      </div>
    </div>
  );
}

/** What a page of settings is given: the bot as it was read, and how to read it again. */
export type SettingsWork = Pick<BotWork, 'bot' | 'refresh'> & {
  bot: Bot;
  detail: NonNullable<BotWork['detail']>;
};
