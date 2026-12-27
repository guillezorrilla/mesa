import type { DoctorReport, InboxItem } from '@mesa/core';
import { Bell, Settings2 } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { HooksUpdateDialog } from '@/features/hooks/HooksUpdateDialog';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { ClearNotificationsDialog } from './ClearNotificationsDialog';
import { NotificationRow } from './NotificationRow';
import { useInbox } from './useInbox';

/** The bell and its dropdown of notices, newest first. */
export function NotificationsMenu(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSession: (id: string) => void;
  onDoctor: () => void;
  onAutomations: () => void;
  /** Opens Usage, where a plan limit notice points. */
  onUsage?: () => void;
  onSettings: () => void;
  /** Runs Doctor again, which records what a fix resolved. */
  onRecheck: () => Promise<void>;
  /** Doctor's latest report: each one records its notices, so the list is read again. */
  doctor?: DoctorReport;
  /** The session open in the window: its notice is read, as the user has gone back to it. */
  session?: string;
}) {
  const {
    inbox,
    items,
    unread,
    acting,
    mark,
    markAll,
    fix,
    allow,
    updating,
    setUpdating,
    recheck,
  } = useInbox(props);
  const [clearing, setClearing] = useState(false);
  /** Why the last gate resolve was refused: its notice is gone, so this menu says it, until closed. */
  const [gateRefused, setGateRefused] = useState<string>();
  // Closing clears it; one refused after the menu closed waits for the next opening.
  const [lastOpen, setLastOpen] = useState(props.open);
  if (props.open !== lastOpen) {
    setLastOpen(props.open);
    if (!props.open) setGateRefused(undefined);
  }
  const openSettings = useOpenSettings();
  const open = (item: InboxItem) => {
    if (!item.read) void mark('notifications.read', [item]);
    props.onOpenChange(false);
    if (item.target.kind === 'session') props.onSession(item.target.id);
    else if (item.target.kind === 'automations') props.onAutomations();
    else if (item.target.kind === 'doctor') props.onDoctor();
    else if (item.target.kind === 'usage') props.onUsage?.();
    else if (item.kind === 'library') openSettings?.('library');
  };
  return (
    <>
      <Popover open={props.open} onOpenChange={props.onOpenChange}>
        <PopoverTrigger asChild>
          <Button
            variant="ghost"
            size="icon-sm"
            data-testid="nav-inbox"
            aria-label={unread.length ? `Notifications, ${unread.length} unread` : 'Notifications'}
            title="Notifications"
            className="relative text-muted-foreground hover:text-foreground"
          >
            <Bell aria-hidden className="size-4" />
            {unread.length > 0 && (
              <span className="absolute top-1 right-1 size-2 rounded-full bg-state-working ring-2 ring-background" />
            )}
          </Button>
        </PopoverTrigger>
        <PopoverContent
          align="end"
          className="w-[28rem] max-w-[calc(100vw-2rem)] overflow-hidden p-0"
          data-testid="inbox-panel"
        >
          <div className="flex items-start justify-between border-b px-4 py-3">
            <div>
              <h2 className="text-sm font-semibold">Notifications</h2>
              <Muted size="xs">{unread.length} unread</Muted>
            </div>
            <div className="flex gap-1">
              <Button
                variant="ghost"
                size="sm"
                className="h-7 text-xs"
                disabled={!unread.length}
                onClick={() => void markAll()}
              >
                Mark all read
              </Button>
              <Button
                variant="ghost"
                size="sm"
                className="h-7 text-xs"
                disabled={!items.length}
                onClick={() => {
                  props.onOpenChange(false);
                  setClearing(true);
                }}
              >
                Clear all
              </Button>
            </div>
          </div>
          {gateRefused && (
            <ErrorLine className="border-b px-4 py-2 text-xs">{gateRefused}</ErrorLine>
          )}
          <ul className="max-h-[60vh] overflow-y-auto">
            {items.map((item) => (
              <NotificationRow
                key={item.id}
                item={item}
                busy={acting}
                onOpen={open}
                onRead={(target) => {
                  if (!target.read) void mark('notifications.read', [target]);
                }}
                onFix={(command) => void fix(command)}
                onAllow={(member) => void allow(member)}
                onClear={(target) => void mark('notifications.clear', [target])}
                onGateDone={async (refused) => {
                  setGateRefused(refused);
                  await inbox.refresh();
                }}
              />
            ))}
            {inbox.data && !items.length && (
              <li className="px-4 py-8 text-center text-sm text-muted-foreground">
                No notices yet.
              </li>
            )}
          </ul>
          <button
            type="button"
            className="flex w-full items-center gap-2 border-t px-4 py-2 text-xs text-muted-foreground hover:bg-accent hover:text-foreground"
            onClick={() => {
              props.onOpenChange(false);
              props.onSettings();
            }}
          >
            <Settings2 aria-hidden className="size-3.5" /> Notification settings
          </button>
        </PopoverContent>
      </Popover>
      {updating && <HooksUpdateDialog onClose={() => setUpdating(false)} onRecheck={recheck} />}
      {clearing && (
        <ClearNotificationsDialog
          count={items.length}
          unread={unread.length}
          onCleared={() => {
            setClearing(false);
            void inbox.refresh();
          }}
          onCancel={() => setClearing(false)}
        />
      )}
    </>
  );
}
