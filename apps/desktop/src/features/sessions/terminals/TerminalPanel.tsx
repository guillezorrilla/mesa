import type { Config } from '@mesa/core';
import { ExternalLink, Maximize2, Minimize2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHeader, CardTitle } from '@/components/ui/card';
import type { OpenWay } from '@/features/files/useOpenFile';
import type { WebLinkPlace } from '@/features/terminal/links/LinkMenuItems';
import { Terminal } from '@/features/terminal/Terminal';
import { SessionAgentIcon } from '../state/SessionAgentIcon';
import { MessageActions } from './MessageActions';

/**
 * One session's embedded terminal under the board: open it in the terminal app, or close it.
 * With `messageActions`, hovering it offers Copy for the latest reply.
 */
export function TerminalPanel(props: {
  sessionId: string;
  agent?: string;
  preferences?: Config['terminal'];
  busy: boolean;
  onOpenExternal: () => void;
  onClose: () => void;
  onFileLink?: (session: string, target: string, way: OpenWay) => void;
  onWebLink?: (session: string, url: string, place?: WebLinkPlace) => void;
  grid?: boolean;
  selected?: boolean;
  /** The session in view: its terminal takes the keyboard. */
  focus?: boolean;
  /** A phone holds its window at the phone's size. */
  held?: boolean;
  zoomed?: boolean;
  onZoom?: () => void;
  messageActions?: boolean;
}) {
  const fill = props.grid || props.selected;
  const terminal = (
    <Terminal
      sessionId={props.sessionId}
      preferences={props.preferences}
      fill={fill}
      focus={props.focus}
      held={props.held}
      onFileLink={props.onFileLink}
      onWebLink={props.onWebLink}
    />
  );
  return (
    <Card
      data-testid="terminal-panel"
      className={
        props.grid || props.selected
          ? 'flex h-full flex-col gap-0 overflow-hidden rounded-none border-0 py-0'
          : 'gap-0 overflow-hidden py-0'
      }
    >
      {!props.selected && (
        <CardHeader className="flex flex-row items-center justify-between gap-2 border-b px-4 py-2">
          <CardTitle className="flex min-w-0 items-center gap-1.5 font-mono text-sm">
            <SessionAgentIcon agent={props.agent} className="size-3.5" />
            <span className="truncate">{props.sessionId}</span>
          </CardTitle>
          <div className="flex shrink-0 gap-1">
            {props.grid && (
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={props.zoomed ? `Unzoom ${props.sessionId}` : `Zoom ${props.sessionId}`}
                onClick={props.onZoom}
              >
                {props.zoomed ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
              </Button>
            )}
            <Button
              variant="ghost"
              size={props.grid ? 'icon-sm' : 'sm'}
              aria-label={props.grid ? `Open ${props.sessionId} in terminal app` : undefined}
              data-testid="open-external-terminal"
              onClick={props.onOpenExternal}
              disabled={props.busy}
            >
              <ExternalLink aria-hidden />
              {!props.grid && 'Open in terminal app'}
            </Button>
            <Button
              variant="ghost"
              size={props.grid ? 'icon-sm' : 'sm'}
              aria-label={props.grid ? `Close ${props.sessionId} tile` : undefined}
              data-testid="close-terminal"
              onClick={props.onClose}
            >
              <X aria-hidden />
              {!props.grid && 'Close'}
            </Button>
          </div>
        </CardHeader>
      )}
      {props.messageActions ? (
        <MessageActions sessionId={props.sessionId} className={fill ? 'flex-1' : undefined}>
          {terminal}
        </MessageActions>
      ) : (
        terminal
      )}
    </Card>
  );
}
