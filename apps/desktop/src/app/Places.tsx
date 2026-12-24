import type { MachineList } from '@mesa/core';
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { MachineDialog, type MachineView } from '@/features/machines/dialog/MachineDialog';
import { MachineDoor } from '@/features/machines/MachineDoor';
import { type AskedPath, PathDialog } from '@/features/machines/PathDialog';
import { MacNotifications } from '@/features/notifications/MacNotifications';
import { MesaRoot } from '@/lib/bridge/MesaRoot';
import type { MachineStatus, NotificationTarget, Platform } from '@/lib/bridge/platform';
import { type Bridge, createClient } from '@/lib/client';
import { machineBridge, notReached } from '@/lib/place/machineBridge';
import { type Place, PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { useAppearance } from './useAppearance';

/** The bridge and the platform to a machine, or to this Mac with none. */
export type Hosts = {
  bridge: (machine?: string) => Bridge;
  platform: (machine?: string) => Platform;
};

/**
 * The place the window shows and everything under it: this Mac, or one machine in its stead. Each
 * place is a tree of its own, so nothing of one is left on the other's screens, and a machine's
 * is there once it has answered for the first time.
 */
export function Places({ hosts, children }: { hosts: Hosts; children: ReactNode }) {
  const [machine, setMachine] = useState<string>();
  const [status, setStatus] = useState<MachineStatus>();
  const [back, setBack] = useState(0);
  /** The `back` whose sessions were read. */
  const [readBack, setReadBack] = useState(0);
  /** How many setup steps changed the machine shown. */
  const [changes, setChanges] = useState(0);
  const [readAt, setReadAt] = useState<number>();
  const [known, setKnown] = useState<MachineList>();
  const [dialog, setDialog] = useState<MachineView>();
  const [asked, setAsked] = useState<AskedPath>();
  const shown = useRef<string>(undefined);
  const last = useRef<{ state?: MachineStatus['state']; read?: number }>({});
  const target = useRef<NotificationTarget>(undefined);
  const guard = useRef<(go: () => void) => void>(undefined);
  const mac = useMemo(() => {
    const bridge = hosts.bridge();
    return { bridge, client: createClient(bridge), platform: hosts.platform() };
  }, [hosts]);

  const refreshKnown = useCallback(async () => {
    // Without the list the menu has this Mac alone; Settings says what is wrong with it.
    const list = await mac.client.call('machines.list').catch(() => undefined);
    if (list?.ok) setKnown(list.data);
  }, [mac]);
  useEffect(() => void refreshKnown(), [refreshKnown]);

  useEffect(() => {
    const listening = mac.platform.machines.onVault(() => void refreshKnown());
    return () => void listening.then((stop) => stop());
  }, [mac, refreshKnown]);

  const heard = useCallback((next: MachineStatus) => {
    const before = last.current.state;
    last.current.state = next.state;
    setStatus(next);
    if (next.state === 'connected' && before !== 'connected') setBack((count) => count + 1);
    if (next.state !== 'connected') setReadAt(last.current.read);
  }, []);
  useEffect(() => {
    const listening = mac.platform.machines.onStatus(({ machine: of, ...next }) => {
      if (of === shown.current) heard(next);
    });
    return () => void listening.then((stop) => stop());
  }, [mac, heard]);

  const change = useCallback(
    (name?: string, opens?: NotificationTarget) => {
      target.current = opens;
      shown.current = name;
      last.current = {};
      setBack(0);
      setReadBack(0);
      setReadAt(undefined);
      setMachine(name);
      setStatus(name ? { state: 'connecting', version: null } : undefined);
      void mac.platform.machines
        .show(name ?? null)
        // One this Mac no longer knows.
        .catch(() => (name ? ({ state: 'away', version: null } as const) : null))
        .then((first) => {
          // News that came first is newer.
          if (first && shown.current === name && !last.current.state) heard(first);
        });
    },
    [mac, heard],
  );
  const show = useCallback(
    (name?: string, opens?: NotificationTarget) => {
      if (shown.current === name) return;
      if (guard.current) guard.current(() => change(name, opens));
      else change(name, opens);
    },
    [change],
  );

  const root = useMemo(() => {
    if (!machine) return { bridge: mac.bridge, platform: mac.platform };
    const bridge = machineBridge(machine, hosts.bridge(machine), mac.bridge, () => {
      last.current.read = Date.now();
    });
    return { bridge, platform: machinePlatform(machine, hosts.platform(machine), setAsked) };
  }, [hosts, mac, machine]);

  // Back after a loss, a call that was lost may have run: actions wait until its sessions are read.
  const connected = status?.state === 'connected';
  useEffect(() => {
    if (!machine || !connected || back < 2) return;
    let active = true;
    void createClient(root.bridge)
      .call('sessions.list')
      .catch(() => undefined)
      .then(() => active && setReadBack(back));
    return () => {
      active = false;
    };
  }, [machine, connected, back, root]);
  const live = !machine || (connected && (back < 2 || readBack === back));
  const takeTarget = useCallback(() => {
    const taken = target.current;
    target.current = undefined;
    return taken;
  }, []);

  const changed = useCallback((name: string) => {
    if (name === shown.current) setChanges((count) => count + 1);
  }, []);

  const place = useMemo<Place>(
    () => ({
      machine,
      status,
      live,
      back,
      reads: back + changes,
      readAt,
      known,
      refreshKnown,
      changed,
      mac: mac.client,
      show,
      takeTarget,
      guard,
      connect: () => {
        if (machine) void mac.platform.machines.connect(machine);
      },
      add: () => setDialog({ view: 'start' }),
      setup: (name) => setDialog({ view: 'setup', name }),
      move: (name) => setDialog({ view: 'move', name }),
    }),
    [
      machine,
      status,
      live,
      back,
      changes,
      readAt,
      known,
      refreshKnown,
      changed,
      mac,
      show,
      takeTarget,
    ],
  );
  return (
    <PlaceContext value={place}>
      <MesaRoot key={machine ?? ''} {...root}>
        {machine && !back ? <Door /> : children}
        {dialog && (
          <MachineDialog view={dialog} onView={setDialog} onClose={() => setDialog(undefined)} />
        )}
        {asked && <PathDialog asked={asked} onDone={() => setAsked(undefined)} />}
      </MesaRoot>
      {machine && (
        <PlaceContext value={THIS_MAC}>
          <MesaRoot bridge={mac.bridge} platform={mac.platform}>
            <MacNotifications />
          </MesaRoot>
        </PlaceContext>
      )}
    </PlaceContext>
  );
}

/** Before a machine has answered it has no appearance of its own, so the last one stays. */
function Door() {
  useAppearance(undefined);
  return <MachineDoor />;
}

/** What the OS does for a machine's screens: what is only of the Mac is left out or asked for. */
function machinePlatform(
  machine: string,
  there: Platform,
  ask: (asked: AskedPath) => void,
): Platform {
  // The Mac's picker shows the Mac's folders, so the path is typed.
  const pick = (kind: AskedPath['kind']) => () =>
    new Promise<string | null>((answer) => ask({ kind, answer }));
  const reached =
    <Rest extends unknown[], T>(
      open: (session: string, url: string, ...rest: Rest) => Promise<T>,
    ) =>
    async (session: string, url: string, ...rest: Rest) => {
      const why = notReached(url, machine);
      if (why) throw new Error(why);
      return open(session, url, ...rest);
    };
  return {
    ...there,
    pickFolder: pick('folder'),
    pickFile: pick('file'),
    browser: {
      ...there.browser,
      open: reached(there.browser.open),
      navigate: reached(there.browser.navigate),
    },
    // A file of the Mac's has no path there.
    fileDrops: { onDrop: async () => () => {} },
    // Its sessions go on while the Mac sleeps.
    awake: {
      hold: () => Promise.reject(new Error('not for a machine')),
      release: async () => {},
    },
  };
}
