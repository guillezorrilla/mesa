import type { Config } from '@mesa/core';
import {
  DEFAULT_TERMINAL_PREFERENCES,
  lightTerminalOptions,
  TERMINAL_COLOR_KEYS,
  type TerminalColors,
  terminalPalette,
} from '@mesa/core/browser';
import { FitAddon } from '@xterm/addon-fit';
import { Terminal as Xterm } from '@xterm/xterm';
import { type OpenWay, wayOf } from '@/features/files/useOpenFile';
import '@xterm/xterm/css/xterm.css';
import { useEffect, useMemo, useRef, useState } from 'react';
import { fromBase64 } from '@/lib/bridge/bytes';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { oneAtATime } from '@/lib/calls/oneAtATime';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';
import { PhoneHoldChip } from './PhoneHoldChip';
import { droppedPaths, terminalInputForKey } from './terminalInput';
import { wheelForwarder } from './terminalWheel';
import { useFocusOnEmptyClick } from './useFocusOnEmptyClick';

/** xterm's theme and contrast for `palette`: a light one also reads a dark agent's colors well. */
const xtermColors = (palette: TerminalColors) => {
  const { extendedAnsi, minimumContrastRatio } = lightTerminalOptions(palette);
  return { theme: { ...palette, extendedAnsi }, minimumContrastRatio };
};

/**
 * An OSC 52 payload (`c;<base64>`): the text a tmux copy sends out, or null for a query or a
 * payload that does not decode (pane output reaches this parser too).
 */
const osc52Text = (data: string) => {
  const encoded = data.slice(data.indexOf(';') + 1);
  if (!encoded || encoded === '?') return null;
  try {
    return new TextDecoder().decode(fromBase64(encoded));
  } catch {
    return null;
  }
};

/**
 * One session's tmux window in the app: xterm.js 6 over the Rust pty (ADR-0007, SP-3). It fits
 * its box, and after each fit the window takes the size (`mesa resize`). A copy in tmux (a mouse
 * drag, with `mouse on`) arrives as OSC 52 and goes to the pasteboard; Cmd+V is the webview's
 * own paste. A file dropped on it types its path, which Claude Code attaches when it is an image.
 * While a phone holds the window at its size (`held`), the view leaves the size alone until Take
 * back, as orca's phone fit. Unmounting closes only the tmux client.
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
  onWebLink?: (session: string, url: string) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const xterm = useRef<Xterm | null>(null);
  const refit = useRef<(() => void) | null>(null);
  const takeBack = useRef<(() => void) | null>(null);
  // Taken back here, until the board's next answer says whether a phone holds it again.
  const [taken, setTaken] = useState(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `held` from the board decides again.
  useEffect(() => setTaken(false), [props.held]);
  const held = Boolean(props.held) && !taken;
  const heldRef = useRef(held);
  heldRef.current = held;
  const onFileLink = useRef(props.onFileLink);
  onFileLink.current = props.onFileLink;
  const onWebLink = useRef(props.onWebLink);
  onWebLink.current = props.onWebLink;
  const focusRef = useRef(props.focus);
  focusRef.current = props.focus;
  const preferences = props.preferences ?? DEFAULT_TERMINAL_PREFERENCES;
  const preferencesRef = useRef(preferences);
  preferencesRef.current = preferences;
  const dark = useInterfaceDark();
  const colors = props.preferences?.colors;
  const palette = useMemo(
    () => terminalPalette({ theme: preferences.theme, colors }, dark),
    [preferences.theme, colors, dark],
  );
  const paletteRef = useRef(palette);
  paletteRef.current = palette;
  const platform = usePlatform();
  const run = useRun();
  const { back } = usePlace();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `back` attaches again once a machine is back.
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    // Option-drag selects in xterm itself (a plain drag goes to tmux's copy mode, `mouse on`).
    const term = new Xterm({
      fontSize: 13,
      cursorBlink: true,
      macOptionClickForcesSelection: true,
      ...xtermColors(paletteRef.current),
    });
    xterm.current = term;
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    // The WebGL addon left live WKWebView panes black after selection; xterm's default renderer
    // displays the same native tmux output through view switches.
    const { terminal, clipboard, fileDrops } = platform;
    term.attachCustomKeyEventHandler((event) => {
      const input = terminalInputForKey(event, preferencesRef.current, term.hasSelection());
      if (input === null) return true;
      event.preventDefault();
      if (input) term.input(input, true);
      return false;
    });
    let termId: string | undefined;
    let closed = false;
    let sent = '';
    const wheel = wheelForwarder({
      view: () => ({
        mouse: term.modes.mouseTrackingMode !== 'none',
        alternate: term.buffer.active.type === 'alternate',
        rows: term.rows,
        cols: term.cols,
        box: term.element?.querySelector('.xterm-screen')?.getBoundingClientRect(),
      }),
      speed: () => preferencesRef.current.scrollSpeed,
      // Wrapped: the browser's frame functions throw when called off `window`.
      frames: {
        request: (run) => requestAnimationFrame(run),
        cancel: (id) => cancelAnimationFrame(id),
      },
      send: (reports) => {
        if (termId) terminal.write(termId, reports).catch(() => {});
      },
    });
    term.attachCustomWheelEventHandler(wheel.onWheel);
    const offs: (() => void)[] = [];
    // The window follows only a real change, one `mesa resize` at a time: a resize drag fires
    // many observations, each `mesa resize` is a CLI run, and two in flight could finish out of
    // order. Changes during one run once after it, at the size the box has then.
    const size = oneAtATime(async () => {
      if (closed) return;
      fit.fit();
      const { cols, rows } = term;
      const at = `${cols}x${rows}`;
      if (!termId || at === sent) return;
      await terminal.resize(termId, cols, rows);
      // While a phone holds the window, only Take back sizes it.
      if (heldRef.current) return;
      sent = at;
      await run('sessions.resize', { id: props.sessionId, cols, rows });
    });
    refit.current = () => void size();
    takeBack.current = () => {
      sent = '';
      size().catch(() => {});
    };
    term.parser.registerOscHandler(52, (data) => {
      const text = osc52Text(data);
      if (text !== null) clipboard.write(text).catch(() => {});
      return true;
    });
    const links = term.registerLinkProvider({
      provideLinks(lineNumber, callback) {
        const text = term.buffer.active.getLine(lineNumber - 1)?.translateToString(true) ?? '';
        const web = [...text.matchAll(/https?:\/\/[^\s<>"'`]+/g)].map((match) => {
          const target = match[0].replace(/[),.;!?\]}]+$/, '');
          const start = (match.index ?? 0) + 1;
          return {
            text: target,
            range: {
              start: { x: start, y: lineNumber },
              end: { x: start + target.length - 1, y: lineNumber },
            },
            activate: () => onWebLink.current?.(props.sessionId, target),
          };
        });
        const matches = [
          ...text.matchAll(
            /(?:^|[\s('"`])((?:\/?[\w.@+-]+\/)*[\w.@+-]+\.[\w+-]+:\d+(?::\d+)?)(?=$|[\s),;])/g,
          ),
        ];
        callback([
          ...web,
          ...matches.flatMap((match) => {
            const target = match[1] as string;
            const start = (match.index ?? 0) + match[0].indexOf(target) + 1;
            if (web.some((link) => start >= link.range.start.x && start <= link.range.end.x))
              return [];
            return [
              {
                text: target,
                range: {
                  start: { x: start, y: lineNumber },
                  end: { x: start + target.length - 1, y: lineNumber },
                },
                activate: (event: MouseEvent) =>
                  onFileLink.current?.(props.sessionId, target, wayOf(event)),
              },
            ];
          }),
        ]);
      },
    });
    term.onData((data) => {
      // After the attach ended, a keystroke has nowhere to go.
      if (termId) terminal.write(termId, data).catch(() => {});
    });
    fileDrops
      .onDrop(({ paths, x, y }) => {
        // What is on top there: not a dialog over it, a hidden tile or one scrolled out of view.
        if (!el.contains(document.elementFromPoint(x, y))) return;
        // paste: wrapped in bracketed paste when the agent asked for it, as a typed path is not.
        term.paste(droppedPaths(paths));
        term.focus();
      })
      .then((off) => (closed ? off() : offs.push(off)))
      .catch(() => {});
    (async () => {
      fit.fit();
      const id = await terminal.open(props.sessionId, term.cols, term.rows);
      termId = id;
      offs.push(await terminal.onData(id, (chunk) => term.write(chunk)));
      offs.push(await terminal.onExit(id, () => term.write('\r\n[detached]\r\n')));
      // Unmounted meanwhile: the cleanup below already ran, so undo what came after it.
      if (closed) {
        for (const off of offs) off();
        return terminal.close(id);
      }
      await terminal.ready(id);
      if (focusRef.current) term.focus();
      await size();
    })().catch((e) => {
      if (!closed)
        term.write(`\r\ncould not attach: ${e instanceof Error ? e.message : String(e)}\r\n`);
    });
    const observer = new ResizeObserver(() => {
      // A hidden Board (another screen open) leaves the box no width: the window keeps its size.
      if (el.clientWidth) size().catch(() => {});
    });
    observer.observe(el);
    return () => {
      closed = true;
      wheel.dispose();
      observer.disconnect();
      for (const off of offs) off();
      links.dispose();
      if (termId) terminal.close(termId);
      term.dispose();
      xterm.current = null;
      refit.current = null;
      takeBack.current = null;
    };
  }, [platform, run, props.sessionId, back]);
  // Selecting another session (or opening a new one) puts the cursor in its agent.
  useEffect(() => {
    if (props.focus) xterm.current?.focus();
  }, [props.focus]);
  useFocusOnEmptyClick(props.focus, () => xterm.current?.focus());
  useEffect(() => {
    // A config refresh hands custom colors over anew: only a real change repaints the terminal.
    const term = xterm.current;
    if (term && TERMINAL_COLOR_KEYS.some((key) => term.options.theme?.[key] !== palette[key]))
      term.options = xtermColors(palette);
  }, [palette]);
  useEffect(() => {
    const term = xterm.current;
    if (!term) return;
    term.options.fontSize = preferences.fontSize;
    term.options.fontFamily = preferences.fontFamily;
    term.options.macOptionIsMeta = preferences.optionAsMeta;
    // Scrolls xterm's own buffer only; tmux's history follows terminalWheel.ts.
    term.options.scrollSensitivity = preferences.scrollSpeed;
    refit.current?.();
  }, [
    preferences.fontSize,
    preferences.fontFamily,
    preferences.optionAsMeta,
    preferences.scrollSpeed,
  ]);
  return (
    <div className={props.fill ? 'relative flex min-h-0 flex-1 flex-col' : 'relative'}>
      <div
        ref={host}
        className={
          props.fill ? 'terminal-host min-h-[240px] flex-1 p-1' : 'terminal-host h-[420px] p-1'
        }
        style={{ background: palette.background }}
        data-testid={`terminal-${props.sessionId}`}
      />
      {held ? (
        <PhoneHoldChip
          onTakeBack={() => {
            heldRef.current = false;
            setTaken(true);
            takeBack.current?.();
          }}
        />
      ) : null}
    </div>
  );
}
