import type { Config } from '@mesa/core';
import { FIXED_SHORTCUTS, TERMINAL_COLOR_KEYS, type TerminalColors } from '@mesa/core/browser';
import { FitAddon } from '@xterm/addon-fit';
import { Terminal as Xterm } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import { useEffect, useEffectEvent, useLayoutEffect, useRef } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { oneAtATime } from '@/lib/calls/oneAtATime';
import { useCall, useRun } from '@/lib/calls/useCommand';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { usePlace } from '@/lib/place/usePlace';
import { fontLoaded, sameFont } from './fontLoaded';
import { type FoundLink, linkProvider } from './links/linkProvider';
import { osc52Text } from './osc52';
import { type Point, takeRightClicks } from './rightClicks';
import { droppedPaths, terminalInputForKey } from './terminalInput';
import { wheelForwarder } from './terminalWheel';
import { xtermColors } from './xtermColors';

/**
 * xterm.js 6 over the Rust pty of one session's tmux window (ADR-0007, SP-3), in the box of the
 * `host` it returns. It fits its box, and after each fit the window takes the size (`mesa resize`),
 * but not while a phone holds it at its own (`held`). A copy in tmux (a mouse drag, with `mouse on`)
 * arrives as OSC 52 and goes to the pasteboard; Cmd+V is the webview's own paste. A file dropped on
 * it types its path, which Claude Code attaches when it is an image. Unmounting closes only the
 * tmux client.
 */
export function useXterm(props: {
  sessionId: string;
  preferences: Omit<Config['terminal'], 'app'>;
  palette: TerminalColors;
  focus?: boolean;
  held: boolean;
  onLink: (link: FoundLink, event: MouseEvent) => void;
  /** A right-click that no program in the terminal takes. */
  onMenu: (at: Point) => void;
  /** Cmd+F with the keyboard in the terminal. */
  onFind: () => void;
}) {
  const { preferences, palette, held } = props;
  const host = useRef<HTMLDivElement>(null);
  const xterm = useRef<Xterm | null>(null);
  const refit = useRef<(() => void) | null>(null);
  const takeBack = useRef<(() => void) | null>(null);
  // A ref, as Take back lets go of the size at once, before the next render.
  const heldRef = useRef(held);
  useLayoutEffect(() => {
    heldRef.current = held;
  }, [held]);
  const colorsNow = useEffectEvent(() => xtermColors(palette));
  const fontNow = useEffectEvent(() => ({
    fontSize: preferences.fontSize,
    fontFamily: preferences.fontFamily,
  }));
  const inputFor = useEffectEvent((event: KeyboardEvent, selected: boolean) =>
    terminalInputForKey(event, preferences, selected),
  );
  const scrollSpeed = useEffectEvent(() => preferences.scrollSpeed);
  const wantsFocus = useEffectEvent(() => props.focus);
  const follow = useEffectEvent(props.onLink);
  const menu = useEffectEvent(props.onMenu);
  const find = useEffectEvent(props.onFind);
  const platform = usePlatform();
  const run = useRun();
  const call = useCall();
  const { back } = usePlace();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `back` attaches again once a machine is back.
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    // xterm also calls a link for a right-click, and for a drag that starts and ends on it.
    let down: MouseEvent | undefined;
    const press = (event: MouseEvent) => {
      down = event;
    };
    el.addEventListener('mousedown', press, true);
    const open = (link: FoundLink, event: MouseEvent) => {
      const from = down ?? event;
      const moved = Math.hypot(event.clientX - from.clientX, event.clientY - from.clientY) > 4;
      if (event.button || event.ctrlKey || moved) return;
      follow(link, event);
    };
    // Option-drag selects in xterm itself (a plain drag goes to tmux's copy mode, `mouse on`).
    const term = new Xterm({
      cursorBlink: true,
      macOptionClickForcesSelection: true,
      // The links a program marks itself (OSC 8, http only), also while it has the mouse. Their
      // words can hide the address, so hovering shows it.
      linkHandler: {
        activate: (event, target) => open({ kind: 'web', target, at: 0 }, event),
        hover: (_event, target) => {
          el.title = target;
        },
        leave: () => {
          el.title = '';
        },
      },
      ...colorsNow(),
    });
    xterm.current = term;
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    // The WebGL addon left live WKWebView panes black after selection; xterm's default renderer
    // displays the same native tmux output through view switches.
    const { terminal, clipboard, fileDrops } = platform;
    const taken = async () => {
      const shown = await call('sessions.scrollback', { id: props.sessionId, lines: 1 });
      return shown.ok && shown.data.mouse;
    };
    term.attachCustomKeyEventHandler((event) => {
      // Command only: Ctrl+F is the program's.
      const own = event.type === 'keydown' && event.metaKey;
      if (own && pressed(event, FIXED_SHORTCUTS.findInTerminal)) {
        event.preventDefault();
        find();
        return false;
      }
      const input = inputFor(event, term.hasSelection());
      if (input === null) return true;
      event.preventDefault();
      if (input) term.input(input, true);
      return false;
    });
    let termId: string | undefined;
    let closed = false;
    let sent = '';
    const send = (reports: string) => {
      if (termId) terminal.write(termId, reports).catch(() => {});
    };
    const view = () => ({
      mouse: term.modes.mouseTrackingMode !== 'none',
      alternate: term.buffer.active.type === 'alternate',
      rows: term.rows,
      cols: term.cols,
      box: term.element?.querySelector('.xterm-screen')?.getBoundingClientRect(),
    });
    const wheel = wheelForwarder({
      view,
      speed: () => scrollSpeed(),
      // Wrapped: the browser's frame functions throw when called off `window`.
      frames: {
        request: (run) => requestAnimationFrame(run),
        cancel: (id) => cancelAnimationFrame(id),
      },
      send,
    });
    term.attachCustomWheelEventHandler(wheel.onWheel);
    const rightClicks = takeRightClicks(el, { view, send, taken, onMenu: (at) => menu(at) });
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
    const links = term.registerLinkProvider(
      linkProvider(term, {
        find: async (target) => {
          const found = await call('files.link', { session: props.sessionId, target });
          return found.ok ? found.data : undefined;
        },
        taken,
        onLink: open,
      }),
    );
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
      let font = fontNow();
      await fontLoaded(font.fontSize, font.fontFamily);
      // The preferences may have come, or changed, meanwhile.
      for (let now = fontNow(); !closed && !sameFont(font, now); now = fontNow()) {
        font = now;
        await fontLoaded(font.fontSize, font.fontFamily);
      }
      if (closed) return;
      term.options = font;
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
      if (wantsFocus()) term.focus();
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
      rightClicks();
      el.removeEventListener('mousedown', press, true);
      el.title = '';
      if (termId) terminal.close(termId);
      term.dispose();
      xterm.current = null;
      refit.current = null;
      takeBack.current = null;
    };
  }, [platform, run, call, props.sessionId, back]);
  // Selecting another session (or opening a new one) puts the cursor in its agent.
  useEffect(() => {
    if (props.focus) xterm.current?.focus();
  }, [props.focus]);
  useEffect(() => {
    // A config refresh hands custom colors over anew: only a real change repaints the terminal.
    const term = xterm.current;
    if (term && TERMINAL_COLOR_KEYS.some((key) => term.options.theme?.[key] !== palette[key]))
      term.options = xtermColors(palette);
  }, [palette]);
  useEffect(() => {
    const term = xterm.current;
    if (!term) return;
    term.options.macOptionIsMeta = preferences.optionAsMeta;
    // Scrolls xterm's own buffer only; tmux's history follows terminalWheel.ts.
    term.options.scrollSensitivity = preferences.scrollSpeed;
  }, [preferences.optionAsMeta, preferences.scrollSpeed]);
  const { fontSize, fontFamily } = preferences;
  useEffect(() => {
    let current = true;
    void fontLoaded(fontSize, fontFamily).then(() => {
      if (!current || !xterm.current) return;
      xterm.current.options = { fontSize, fontFamily };
      refit.current?.();
    });
    return () => {
      current = false;
    };
  }, [fontSize, fontFamily]);
  return {
    host,
    /** The terminal itself, while it is attached. */
    xterm,
    /** Sizes the window to this view again, whatever holds it. */
    takeBack: () => {
      heldRef.current = false;
      takeBack.current?.();
    },
  };
}
