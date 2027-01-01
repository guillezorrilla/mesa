import type {
  BrowserHost,
  ChatFollowHost,
  FileDrop,
  MachineHost,
  MachineStatus,
  Platform,
  StudioWindowHost,
  TerminalHost,
  UpdateHost,
  UpdateStatus,
  VoiceHost,
} from '../bridge/platform';

/** The updater in memory: `push` plays a status, and every action is recorded. */
export function fakeUpdates(initial: Partial<UpdateStatus> = {}) {
  const calls: string[] = [];
  let status: UpdateStatus = {
    phase: 'idle',
    version: null,
    channel: 'beta',
    message: null,
    page: 'https://github.com/guillezorrilla/mesa/releases',
    revoked: null,
    dismissed: false,
    ...initial,
  };
  const listeners = new Set<(status: UpdateStatus) => void>();
  const push = (change: Partial<UpdateStatus>) => {
    status = { ...status, ...change };
    for (const listener of listeners) listener(status);
  };
  const host: UpdateHost = {
    status: async () => status,
    onStatus: async (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    check: async () => void calls.push('check'),
    later: async () => {
      calls.push('later');
      push({ dismissed: true });
    },
    install: async () => void calls.push('install'),
    openPage: async () => void calls.push('openPage'),
    quit: async () => void calls.push('quit'),
  };
  return { host, calls, push };
}

/** Terminals in memory: every call recorded, and `push` plays output into an open one. */
export function fakeTerminals() {
  const calls: (string | number)[][] = [];
  const data = new Map<string, (bytes: Uint8Array) => void>();
  const exits = new Map<string, () => void>();
  let next = 0;
  const host: TerminalHost = {
    open: async (sessionId, cols, rows) => {
      calls.push(['open', sessionId, cols, rows]);
      next += 1;
      return `t${next}`;
    },
    write: async (termId, text) => void calls.push(['write', termId, text]),
    resize: async (termId, cols, rows) => void calls.push(['resize', termId, cols, rows]),
    close: async (termId) => void calls.push(['close', termId]),
    onData: async (termId, listener) => {
      data.set(termId, listener);
      return () => data.delete(termId);
    },
    onExit: async (termId, listener) => {
      exits.set(termId, listener);
      return () => exits.delete(termId);
    },
    ready: async (termId) => void calls.push(['ready', termId]),
  };
  const push = (termId: string, text: string) => data.get(termId)?.(new TextEncoder().encode(text));
  const exit = (termId: string) => exits.get(termId)?.();
  return { host, calls, push, exit };
}

/**
 * Rust's chat follows: `push` prints one `mesa chat --follow` line on the open follow. A request
 * written to it is answered by `answer` (its argv, without --json), as `mesa chat --follow` runs
 * it; without `answer` a write is refused, so the bridge answers instead.
 */
export function fakeFollows(answer?: (argv: string[]) => unknown) {
  const calls: (string | number)[][] = [];
  const lines = new Map<string, (line: string) => void>();
  const exits = new Map<string, () => void>();
  let next = 0;
  const host: ChatFollowHost = {
    api: async (command) => {
      calls.push([command]);
      return `f${++next}`;
    },
    open: async (sessionId, count) => {
      calls.push(['open', sessionId, count]);
      next += 1;
      return `f${next}`;
    },
    onLine: async (followId, listener) => {
      lines.set(followId, listener);
      return () => lines.delete(followId);
    },
    onExit: async (followId, listener) => {
      exits.set(followId, listener);
      return () => exits.delete(followId);
    },
    ready: async (followId) => void calls.push(['ready', followId]),
    write: async (followId, line) => {
      if (!answer) throw new Error("the chat's follow is not running");
      const { id, argv } = JSON.parse(line) as { id: string; argv: string[] };
      calls.push(['write', followId, ...argv]);
      const reply = await answer(argv);
      queueMicrotask(() => lines.get(followId)?.(JSON.stringify({ type: 'reply', id, reply })));
    },
    close: async (followId) => void calls.push(['close', followId]),
  };
  /** The open follow ends for good, as a stopped host's does. */
  const exit = () => {
    for (const listener of exits.values()) listener();
  };
  const push = (line: object) => {
    for (const listener of lines.values()) listener(JSON.stringify(line));
  };
  return { host, calls, push, exit };
}

/** The Rust watcher on `sessions/events/`: `push` plays one debounced change. */
export function fakeSessionEvents() {
  const listeners = new Set<() => void>();
  const host: Platform['sessions'] = {
    onChanged: async (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  return {
    host,
    push: () => {
      for (const listener of listeners) listener();
    },
  };
}

/** The disk under the file tree: `folders` are those watched now, and `push` plays a change. */
export function fakeFileWatch() {
  const watches = new Set<{ folders: string[]; handler: () => void }>();
  const host: Platform['files'] = {
    onChanged: async (folders, handler) => {
      const watch = { folders, handler };
      watches.add(watch);
      return () => watches.delete(watch);
    },
  };
  return {
    host,
    folders: () => [...watches].flatMap((watch) => watch.folders),
    push: () => {
      for (const { handler } of watches) handler();
    },
  };
}

/** Files dropped on the window, handed to every terminal listening. */
export function fakeFileDrops() {
  const listeners = new Set<(drop: FileDrop) => void>();
  const host: Platform['fileDrops'] = {
    onDrop: async (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  return {
    host,
    push: (drop: FileDrop) => {
      for (const listener of listeners) listener(drop);
    },
  };
}

/**
 * API Studio's own window: a second document, with the keyboard while it is open. `refuse` opens
 * none, and `closeButton` is the window's own.
 */
export function fakeStudioWindow({ refuse = false } = {}) {
  const calls: string[] = [];
  const listeners = new Set<() => void>();
  let page: Document | undefined;
  const host: StudioWindowHost = {
    open: () => {
      calls.push('open');
      if (refuse) return null;
      page = document.implementation.createHTMLDocument('');
      page.hasFocus = () => true;
      return { document: page } as Window;
    },
    onClosing: async (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    close: async () => {
      calls.push('close');
      page = undefined;
    },
    focus: async (main) => void calls.push(main ? 'focus Mesa' : 'focus Studio'),
  };
  return {
    host,
    calls,
    /** What is drawn in it; undefined while it is closed. */
    page: () => page,
    closeButton: () => {
      for (const listener of listeners) listener();
    },
  };
}

/** The connection to a machine: what the app asked of it, and `say` plays its news. */
export function fakeMachines(first: MachineStatus = { state: 'connecting', version: null }) {
  const listeners = new Set<Parameters<MachineHost['onStatus']>[0]>();
  const vaults = new Set<(machine: string) => void>();
  const calls: string[] = [];
  const host: MachineHost = {
    show: async (machine) => {
      calls.push(`show ${machine ?? 'this Mac'}`);
      return machine ? first : null;
    },
    connect: async (machine) => void calls.push(`connect ${machine}`),
    onVault: async (listener) => {
      vaults.add(listener);
      return () => vaults.delete(listener);
    },
    signIn: async (machine, agent) => {
      calls.push(`sign in ${agent} on ${machine}`);
      return 'sign-in';
    },
    signInCode: async (machine, host, agree, more) => {
      const how = `${agree ? ', terms agreed' : ''}${more ? ', one more' : ''}`;
      calls.push(`sign in to ${host} on ${machine}${how}`);
      return 'sign-in';
    },
    install: async (machine) => {
      calls.push(`install on ${machine}`);
      return 'install';
    },
    welcome: async (machine, agent) => {
      calls.push(`questions of ${agent} on ${machine}`);
      return 'welcome';
    },
    onStatus: async (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  return {
    host,
    calls,
    /** The copy of its vault moved on. */
    vault: (machine: string) => {
      for (const listener of vaults) listener(machine);
    },
    say: (machine: string, state: MachineStatus['state'], version: string | null = '1.4.0') => {
      for (const listener of listeners) listener({ machine, state, version });
    },
  };
}

/**
 * Speech in memory: `said` is what was read aloud and `calls` each listen and stop. `hear` plays what
 * the microphone heard so far, `finish` ends what is read, and `lock` locks the Mac.
 */
export function fakeVoice({ refuse }: { refuse?: string } = {}) {
  const calls: string[] = [];
  const said: string[][] = [];
  const locks = new Set<() => void>();
  let ears: Parameters<VoiceHost['listen']>[0] | undefined;
  let finish: (() => void) | undefined;
  const host: VoiceHost = {
    speak: (parts, onEnd) => {
      said.push([...parts]);
      finish = onEnd;
      return () => {
        calls.push('silence');
        finish = undefined;
      };
    },
    listen: async (on) => {
      calls.push('listen');
      if (refuse) throw new Error(refuse);
      ears = on;
      return () => {
        calls.push('deaf');
        ears = undefined;
      };
    },
    onLocked: async (handler) => {
      locks.add(handler);
      return () => locks.delete(handler);
    },
  };
  return {
    host,
    calls,
    said,
    listening: () => ears !== undefined,
    speaking: () => finish !== undefined,
    hear: (text: string) => ears?.heard(text),
    fail: (why: string) => ears?.ended(why),
    finish: () => {
      const end = finish;
      finish = undefined;
      end?.();
    },
    lock: () => {
      for (const handler of locks) handler();
    },
  };
}

/** A platform whose pickers return `folder` and `file` (none: the user cancelled), recording
 * the pasteboard, each file saved, each Dock badge count, and each profile switched to. */
export const fakePlatform = ({
  folder = null,
  file = null,
  terminal = fakeTerminals().host,
  follow = fakeFollows().host,
  browser = {
    owner: async () => ({ pid: 42, socket: '/tmp/mesa-browser-42.sock' }),
    open: async () => 'browser-test',
    navigate: async () => {},
    preview: async () => {},
    allow: async () => {},
    previewState: async () => {
      throw new Error('the preview is closed');
    },
    onPreviewPage: async () => () => {},
    onWants: async () => () => {},
    bounds: async () => {},
    hide: async () => {},
    show: async () => {},
    close: async () => {},
    probe: async () => ({ url: 'https://example.test/', title: 'Example', heading: 'Example' }),
    back: async () => {},
    forward: async () => {},
    reload: async () => {},
    pickStart: async () => {},
    pickResult: async () => null,
    onLoad: async () => () => {},
  },
  deepLinks = { current: async () => null, onOpen: async () => () => {} },
  notifications = {
    status: async () => ({
      authorization: 'not-determined' as const,
      alertsEnabled: false,
      soundsEnabled: false,
    }),
    requestPermission: async () => ({
      authorization: 'authorized' as const,
      alertsEnabled: true,
      soundsEnabled: true,
    }),
    send: async () => {},
    onOpen: async () => () => {},
    takeOpened: async () => null,
  },
  lifecycle = { onCloseRequested: async () => () => {}, close: async () => {} },
  updates = fakeUpdates().host,
  menu = { about: async () => {} },
  fileDrops = fakeFileDrops().host,
  sessions = fakeSessionEvents().host,
  files = fakeFileWatch().host,
  machines = fakeMachines().host,
  studioWindow = fakeStudioWindow().host,
  voice = fakeVoice().host,
}: {
  folder?: string | null;
  file?: string | null;
  terminal?: TerminalHost;
  follow?: ChatFollowHost;
  browser?: BrowserHost;
  deepLinks?: Platform['deepLinks'];
  notifications?: Platform['notifications'];
  lifecycle?: Platform['lifecycle'];
  updates?: UpdateHost;
  menu?: Platform['menu'];
  fileDrops?: Platform['fileDrops'];
  sessions?: Platform['sessions'];
  files?: Platform['files'];
  machines?: MachineHost;
  studioWindow?: StudioWindowHost;
  voice?: VoiceHost;
} = {}): Platform & {
  pasteboard: string[];
  /** Each file saved to Downloads: its name and text. */
  saved: [name: string, text: string][];
  badges: number[];
  /** Each hold and release the app asked for, in order. */
  awake: Platform['awake'] & { calls: ('hold' | 'release')[] };
  switched: string[];
} => {
  const pasteboard: string[] = [];
  const saved: [string, string][] = [];
  const badges: number[] = [];
  const awake: ('hold' | 'release')[] = [];
  const switched: string[] = [];
  return {
    lifecycle,
    pickFolder: async () => folder,
    pickFile: async () => file,
    deepLinks,
    notifications,
    terminal,
    follow,
    browser,
    fileDrops,
    sessions,
    files,
    machines,
    studioWindow,
    clipboard: { write: async (text) => void pasteboard.push(text) },
    pasteboard,
    downloads: {
      save: async (name, text) => {
        saved.push([name, text]);
        return name;
      },
    },
    saved,
    dock: { badge: async (count) => void badges.push(count) },
    badges,
    awake: {
      hold: async () => void awake.push('hold'),
      release: async () => void awake.push('release'),
      calls: awake,
    },
    voice,
    updates,
    menu,
    profiles: { switch: async (name) => void switched.push(name) },
    switched,
  };
};
