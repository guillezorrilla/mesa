import type { Config } from '@mesa/core';
import { DEFAULT_TERMINAL_PREFERENCES, terminalPalette } from '@mesa/core/browser';
import { useMemo, useState } from 'react';
import { PointMenu } from '@/components/controls/PointMenu';
import { type OpenWay, wayOf } from '@/features/files/useOpenFile';
import { useRun } from '@/lib/calls/useCommand';
import { useResetState } from '@/lib/useResetState';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';
import { TerminalFind } from './find/TerminalFind';
import type { Shown } from './find/useTerminalFind';
import { LinkMenuItems, type WebLinkPlace } from './links/LinkMenuItems';
import type { FoundLink } from './links/linkProvider';
import { PhoneHoldChip } from './PhoneHoldChip';
import type { Point } from './rightClicks';
import { TerminalMenuItems } from './TerminalMenuItems';
import { xtermColors } from './terminalColors';
import { useFocusOnEmptyClick } from './useFocusOnEmptyClick';
import { useTerminalActions } from './useTerminalActions';
import { useXterm } from './useXterm';

/**
 * One session's tmux window in the app (useXterm), with its find bar and its menus: a link's on a
 * click, and the terminal's own on a right-click. While a phone holds the window at its size
 * (`held`), the view leaves the size alone until Take back, as orca's phone fit.
 */
export function Terminal(props: {
  sessionId: string;
  preferences?: Config['terminal'];
  fill?: boolean;
  /** Takes the keyboard once attached, and again whenever it turns true: the session in view. */
  focus?: boolean;
  /** A phone holds its window at the phone's size (the row's `held`). */
  held?: boolean;
  onFileLink?: (session: string, target: string, way: OpenWay) => void;
  /** Opens a web address in `place`, or without one where the setting says. */
  onWebLink?: (session: string, url: string, place?: WebLinkPlace) => void;
}) {
  const { sessionId } = props;
  const preferences = props.preferences ?? DEFAULT_TERMINAL_PREFERENCES;
  const dark = useInterfaceDark();
  const colors = props.preferences?.colors;
  // The same palette until its colours change, for the effect that repaints the terminal.
  const palette = useMemo(
    () => terminalPalette({ theme: preferences.theme, colors }, dark),
    [preferences.theme, colors, dark],
  );
  // Taken back here, until the board's next answer says whether a phone holds it again.
  const [taken, setTaken] = useResetState(false, props.held);
  const held = Boolean(props.held) && !taken;
  const [menu, setMenu] = useState<{ at: Point; link?: FoundLink; selected?: string }>();
  const [shown, setShown] = useState<Shown>();
  const run = useRun();
  const actions = useTerminalActions(sessionId);
  const openFile = ({ target }: FoundLink, way: OpenWay) =>
    props.onFileLink?.(sessionId, target, way);
  const find = async () => {
    const all = await run('sessions.scrollback', { id: sessionId });
    // A full-screen program that has the mouse has a find of its own.
    if (all && !all.mouse) setShown({ ...all, rows: xterm.current?.rows ?? 24 });
  };
  const { host, xterm, takeBack } = useXterm({
    sessionId,
    preferences,
    palette,
    focus: props.focus,
    held,
    onLink: (link, event) => {
      if (!event.metaKey) setMenu({ at: { x: event.clientX, y: event.clientY }, link });
      else if (link.kind === 'web') props.onWebLink?.(sessionId, link.target);
      else openFile(link, wayOf(event));
    },
    onMenu: (at) => setMenu({ at, selected: xterm.current?.getSelection() }),
    onFind: () => void find(),
  });
  useFocusOnEmptyClick(props.focus, () => xterm.current?.focus());
  const toTerminal = () => xterm.current?.focus();
  const look = xtermColors(palette);
  const link = menu?.link;
  return (
    <div className={props.fill ? 'relative flex min-h-0 flex-1 flex-col' : 'relative'}>
      <div
        ref={host}
        className={
          props.fill ? 'terminal-host min-h-[240px] flex-1 p-1' : 'terminal-host h-[420px] p-1'
        }
        style={{ background: palette.background }}
        data-testid={`terminal-${sessionId}`}
      />
      {held && (
        <PhoneHoldChip
          onTakeBack={() => {
            setTaken(true);
            takeBack();
          }}
        />
      )}
      {shown && (
        <TerminalFind
          shown={shown}
          look={{ ...look, fontSize: preferences.fontSize, fontFamily: preferences.fontFamily }}
          light={look.minimumContrastRatio > 1}
          background={palette.background}
          onClose={() => {
            setShown(undefined);
            toTerminal();
          }}
        />
      )}
      {menu && (
        <PointMenu
          key={`${menu.at.x},${menu.at.y}`}
          at={menu.at}
          onClose={() => setMenu(undefined)}
          onClosed={toTerminal}
        >
          {link ? (
            <LinkMenuItems
              link={link}
              actions={actions}
              webLinks={preferences.webLinks}
              onFile={(way) => openFile(link, way)}
              onWeb={(place) => props.onWebLink?.(sessionId, link.target, place)}
            />
          ) : (
            <TerminalMenuItems
              selected={menu.selected}
              actions={actions}
              onFind={() => void find()}
            />
          )}
        </PointMenu>
      )}
    </div>
  );
}
