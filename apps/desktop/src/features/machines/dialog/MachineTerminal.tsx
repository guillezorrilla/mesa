import { DEFAULT_TERMINAL_PREFERENCES, terminalPalette } from '@mesa/core/browser';
import { FitAddon } from '@xterm/addon-fit';
import { Terminal as Xterm } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import { useEffect, useEffectEvent, useRef } from 'react';
import { xtermColors } from '@/features/terminal/xtermColors';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { MachineHost } from '@/lib/bridge/platform';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';

/** A command on a machine that asks the person something only they answer, such as their password for sudo or an agent's terms. Nothing else reads what they type. */
export function MachineTerminal(props: {
  /** Starts it, and gives the id of its terminal. */
  open: (machines: MachineHost, cols: number, rows: number) => Promise<string>;
  onExit: () => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const { terminal, machines } = usePlatform();
  const dark = useInterfaceDark();
  const palette = terminalPalette({ theme: DEFAULT_TERMINAL_PREFERENCES.theme }, dark);
  const colors = useEffectEvent(() => xtermColors(palette));
  const onExit = useEffectEvent(props.onExit);
  const start = useEffectEvent(props.open);
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const term = new Xterm({
      fontFamily: DEFAULT_TERMINAL_PREFERENCES.fontFamily,
      fontSize: 12,
      cursorBlink: true,
      ...colors(),
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    fit.fit();
    let id: string | undefined;
    let closed = false;
    const offs: (() => void)[] = [];
    term.onData((data) => {
      if (id) terminal.write(id, data).catch(() => {});
    });
    (async () => {
      const opened = await start(machines, term.cols, term.rows);
      offs.push(await terminal.onData(opened, (chunk) => term.write(chunk)));
      offs.push(
        await terminal.onExit(opened, () => {
          id = undefined;
          term.options.cursorBlink = false;
          if (!closed) onExit();
        }),
      );
      if (closed) {
        for (const off of offs) off();
        return terminal.close(opened);
      }
      id = opened;
      await terminal.ready(opened);
      term.focus();
    })().catch((e) => {
      if (closed) return;
      term.write(`could not start: ${e instanceof Error ? e.message : String(e)}\r\n`);
      onExit();
    });
    return () => {
      closed = true;
      for (const off of offs) off();
      if (id) terminal.close(id);
      term.dispose();
    };
  }, [terminal, machines]);
  return (
    <div
      ref={host}
      data-testid="machine-terminal"
      className="terminal-host h-52 overflow-hidden rounded-md border p-2"
      style={{ background: palette.background }}
    />
  );
}
