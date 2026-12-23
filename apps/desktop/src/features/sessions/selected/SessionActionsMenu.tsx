import type { SavedPrompt, TreeRow } from '@mesa/core';
import { isRun, takesPrompt } from '@mesa/core/browser';
import { Download, MoreVertical } from 'lucide-react';
import { Fragment, useRef } from 'react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import type { OpenDialog } from '../dialogs/SessionDialogs';
import type { SessionCommands } from '../useSessionCommands';
import { MessageBox } from './prompt/MessageBox';
import { QueuedMessagesItem } from './prompt/QueuedMessagesItem';
import type { PromptInsert } from './prompt/usePromptInsert';
import type { SessionPrompt } from './prompt/useSessionPrompt';
import { type SessionAction, sessionActions } from './sessionActions';
import { useRunCheck } from './useRunCheck';

/**
 * The selected session's Session actions: one list of what can be done with it now, and the
 * message box that Send a message opens. A session started outside Mesa offers only Adopt.
 */
export function SessionActionsMenu({
  row,
  acting,
  commands,
  prompt,
  insert,
  savedPrompts,
  sharingOff,
  onDialog,
}: {
  row: TreeRow;
  acting: boolean;
  commands: SessionCommands;
  prompt: SessionPrompt;
  insert: PromptInsert;
  savedPrompts?: readonly SavedPrompt[];
  /** Why it may not be shared, if it may not. */
  sharingOff?: string;
  onDialog: (dialog: OpenDialog) => void;
}) {
  const { check, checking } = useRunCheck();
  const trigger = useRef<HTMLButtonElement>(null);
  /** Send a message was picked: the keyboard goes to its box, not back to the button. */
  const toBox = useRef(false);
  const toMessages = () => {
    toBox.current = takesPrompt(row);
    insert.showPrompt();
  };
  const messages = row.managed && !isRun(row) && row.kind !== 'terminal';
  const groups: SessionAction[][] = row.managed
    ? sessionActions({
        row,
        commands,
        sharingOff,
        checking,
        onCheck: () => void check({ ...row, project: row.project }),
        onMessage: toMessages,
        onDialog,
      })
    : [
        [
          {
            icon: Download,
            label: 'Adopt',
            onSelect: () => commands.adopt(row.agentSessionId, row.project ?? undefined),
          },
        ],
      ];
  return (
    <div className="relative">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            ref={trigger}
            variant="ghost"
            size="icon-sm"
            aria-label="Session actions"
            className="text-muted-foreground"
          >
            <MoreVertical aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="end"
          className="max-h-(--radix-dropdown-menu-content-available-height) w-60 overflow-y-auto"
          onCloseAutoFocus={(event) => {
            if (!toBox.current) return;
            toBox.current = false;
            event.preventDefault();
            insert.promptField.current?.focus();
          }}
        >
          {messages && <QueuedMessagesItem sessionId={row.id} onSelect={toMessages} />}
          {groups.map((group, index) => (
            <Fragment key={group[0]?.label}>
              {index > 0 && <DropdownMenuSeparator />}
              {group.map(({ icon: Icon, label, blocked, title, danger, onSelect }) => (
                <DropdownMenuItem
                  key={label}
                  disabled={acting || Boolean(blocked)}
                  title={title}
                  onSelect={onSelect}
                  className={cn(danger && 'text-destructive focus:text-destructive')}
                >
                  <Icon
                    aria-hidden
                    className={cn(
                      'size-4 shrink-0',
                      blocked && 'self-start mt-0.5',
                      !danger && 'text-muted-foreground',
                    )}
                  />
                  <span className="min-w-0">
                    {label}
                    {blocked && <span className="block text-xs">{blocked}</span>}
                  </span>
                </DropdownMenuItem>
              ))}
            </Fragment>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      {messages && (
        <MessageBox
          row={row}
          acting={acting}
          prompt={prompt}
          insert={insert}
          savedPrompts={savedPrompts}
          onClose={() => {
            insert.setBoxOpen(false);
            trigger.current?.focus();
          }}
        />
      )}
    </div>
  );
}
