import type { DeliveryPlan } from '@mesa/core';

export type NativeNotice = Exclude<DeliveryPlan, { kind: 'none' }>;
export type NotificationStatus = {
  authorization:
    | 'not-determined'
    | 'denied'
    | 'authorized'
    | 'provisional'
    | 'ephemeral'
    | 'unknown';
  alertsEnabled: boolean;
  soundsEnabled: boolean;
};

/**
 * A Structured session's live chat (Rust `follow_*`, ADR-0029): one `mesa chat --follow` per open
 * chat, each of its JSON lines passed on, started again with back-off if it dies.
 */
export type ChatFollowHost = {
  /** A local API exchange, or a server on this Mac, with the same line and close controls. */
  api: (command: 'protocol' | 'mock' | 'capture') => Promise<string>;
  /** Starts following the session's chat, its newest `count` replies first; resolves its id. */
  open: (sessionId: string, count: number) => Promise<string>;
  /** Each line it prints (`ChatFollowLine` as JSON); returns the unsubscribe. */
  onLine: (followId: string, listener: (line: string) => void) => Promise<() => void>;
  /** It ended for good: its host stopped, or mesa could not start. Returns the unsubscribe. */
  onExit: (followId: string, listener: () => void) => Promise<() => void>;
  /** The renderer listens now: lines held until then come out. */
  ready: (followId: string) => Promise<void>;
  /** Writes one request line to its stdin (a `reply` line answers it); refused while it restarts. */
  write: (followId: string, line: string) => Promise<void>;
  /** Kills its process; nothing starts it again. */
  close: (followId: string) => Promise<void>;
};

/** A terminal the app runs on a session's tmux window (Rust `term_*`, ADR-0007). */
export type TerminalHost = {
  /** Attaches a new terminal of `cols` x `rows` to the session's window; resolves its id. */
  open: (sessionId: string, cols: number, rows: number) => Promise<string>;
  write: (termId: string, data: string) => Promise<void>;
  /** The terminal's own size; the window follows with `mesa resize`. */
  resize: (termId: string, cols: number, rows: number) => Promise<void>;
  /** Ends the terminal's tmux client; the window and its agent keep running. */
  close: (termId: string) => Promise<void>;
  /** Output as it comes, and the end of the attach; each returns its unsubscribe. */
  onData: (termId: string, listener: (bytes: Uint8Array) => void) => Promise<() => void>;
  onExit: (termId: string, listener: () => void) => Promise<() => void>;
  /** The listeners are in place: output held since open is sent, then the rest as it comes. */
  ready: (termId: string) => Promise<void>;
};

/** Files dropped on the window: their paths, and where, in CSS pixels from its top left. */
export type FileDrop = { paths: string[]; x: number; y: number };

export type BrowserBounds = { x: number; y: number; width: number; height: number };
export type BrowserProbe = { url: string; title: string; heading: string };
/** An HTML file of a checkout, on a machine when its project is there. */
export type PreviewPage = { machine?: string; project: string; checkout?: string; path: string };
/** What the page of a preview wants, for the person to decide: a folder's files, or a web address. */
export type PreviewWants = { kind: 'folder' | 'link'; value: string };
export type BrowserSelection = { url: string; title: string; selector: string; text: string };
/** Native child WKWebView; the remote page has no Mesa command capability. */
export type BrowserHost = {
  owner: () => Promise<{ pid: number; socket: string }>;
  open: (sessionId: string, url: string, bounds: BrowserBounds) => Promise<string>;
  /** Shows a file in the session's view, sandboxed (docs/adr/0056), in place of what was there. */
  preview: (sessionId: string, page: PreviewPage, bounds: BrowserBounds) => Promise<void>;
  /** Lets the preview load the files of a folder it asked for, and loads it again. */
  allow: (sessionId: string, folder: string) => Promise<void>;
  /** The page the preview is on now, and the folders it asked for that are not allowed. */
  previewState: (sessionId: string) => Promise<{ path: string; asked: string[] }>;
  /** The preview went on to another of its pages. */
  onPreviewPage: (
    listener: (event: { session: string; path: string }) => void,
  ) => Promise<() => void>;
  onWants: (
    listener: (event: { session: string; wants: PreviewWants }) => void,
  ) => Promise<() => void>;
  navigate: (sessionId: string, url: string) => Promise<void>;
  bounds: (sessionId: string, bounds: BrowserBounds) => Promise<void>;
  /** Hides the view, page and history kept, while its panel is hidden. */
  hide: (sessionId: string) => Promise<void>;
  show: (sessionId: string) => Promise<void>;
  close: (sessionId: string) => Promise<void>;
  probe: (sessionId: string) => Promise<BrowserProbe>;
  back: (sessionId: string) => Promise<void>;
  forward: (sessionId: string) => Promise<void>;
  reload: (sessionId: string) => Promise<void>;
  pickStart: (sessionId: string) => Promise<void>;
  pickResult: (sessionId: string) => Promise<BrowserSelection | null>;
  onLoad: (listener: (event: { session: string; url: string }) => void) => Promise<() => void>;
};

/** What the app's updater reports (Rust updater.rs, ADR-0018). */
export type UpdateStatus = {
  phase: 'idle' | 'checking' | 'downloading' | 'ready' | 'up-to-date' | 'unsupported' | 'failed';
  /** The newer version, once a check found one. */
  version: string | null;
  channel: string | null;
  /** Why the check failed, or why this build cannot update itself. */
  message: string | null;
  /** Where to download Mesa by hand. */
  page: string | null;
  revoked: { version: string; reason: string } | null;
  /** Later was chosen for `version`. */
  dismissed: boolean;
};

/** The app's own updates: Rust checks, downloads and verifies; the renderer only shows them. */
export type UpdateHost = {
  status: () => Promise<UpdateStatus>;
  onStatus: (listener: (status: UpdateStatus) => void) => Promise<() => void>;
  /** A check asked for by the person: shows a dismissed update again. */
  check: () => Promise<void>;
  later: () => Promise<void>;
  /** Replaces the app and relaunches it. */
  install: () => Promise<void>;
  openPage: () => Promise<void>;
  /** Quits at once, from the revoked dialog. */
  quit: () => Promise<void>;
};

/** The connection to the machine the window shows (Rust machines/, ADR-0048). */
export type MachineStatus = {
  /** The first try, connected, a later try, or waiting for the next one. */
  state: 'connecting' | 'connected' | 'reconnecting' | 'away';
  /** The Mesa there, once it has answered. */
  version: string | null;
};
export type MachineHost = {
  /** Connects to a machine, or with none ends the connection: the window shows this Mac. */
  show: (machine: string | null) => Promise<MachineStatus | null>;
  /** Tries now rather than at the next try. */
  connect: (machine: string) => Promise<void>;
  onStatus: (handler: (status: MachineStatus & { machine: string }) => void) => Promise<() => void>;
  /** This Mac's copy of a machine's vault moved on, or stopped. */
  onVault: (handler: (machine: string) => void) => Promise<() => void>;
  /** Starts an agent's sign-in there; its lines (`SignInLine`) and codes go as a `follow` of this id. */
  signIn: (machine: string, agent: string) => Promise<string>;
  /**
   * The same for a code host's; `agree` once the person agreed to the terms of its program. `more` is for one
   * signed in to: another GitHub account, or Atlassian beside Bitbucket.
   */
  signInCode: (machine: string, host: string, agree: boolean, more: boolean) => Promise<string>;
  /** Starts what is left to install there; what it shows and what is typed go as a `terminal` of this id. */
  install: (machine: string, cols: number, rows: number) => Promise<string>;
  /** The same for the first questions of an agent there, such as its terms, which the person answers. */
  welcome: (machine: string, agent: string, cols: number, rows: number) => Promise<string>;
};

/** What a clicked notification opens, on a machine when it came from one. */
export type NotificationTarget = NativeNotice['target'] & { machine?: string | null };

/** API Studio's own window (Rust studio_window.rs, ADR-0065): a blank one this page draws in. */
export type StudioWindowHost = {
  /** Opens it, in the click itself; null when it did not open. */
  open: () => Window | null;
  /** Its close button was used, or it is gone. Returns the unsubscribe. */
  onClosing: (handler: () => void) => Promise<() => void>;
  /** Resolves once another may open. */
  close: () => Promise<void>;
  /** Puts it in front, or with `main` Mesa's own window. */
  focus: (main: boolean) => Promise<void>;
};

/** Speech both ways (ADR-0067), all of it on this Mac: no sound and no text goes anywhere else. */
export type VoiceHost = {
  /** Reads `parts` aloud in order, in place of what was being read; `onEnd` once all are. Returns the stop. */
  speak: (parts: readonly string[], onEnd: () => void) => () => void;
  /**
   * Listens with the microphone, which macOS asks about the first time; rejects with why it cannot.
   * `heard` gets all that was said so far, and `ended` why it ended by itself. Resolves to the stop.
   */
  listen: (on: {
    heard: (text: string) => void;
    ended: (why: string | null) => void;
  }) => Promise<() => void>;
  /** The screen was locked, which ended any listening. Returns the unsubscribe. */
  onLocked: (handler: () => void) => Promise<() => void>;
};

/** What the app asks of the OS itself, apart from mesa: dialogs, terminals, the pasteboard. A seam like the bridge. */
export type Platform = {
  lifecycle: {
    onCloseRequested: (
      handler: (event: { preventDefault: () => void }) => void,
    ) => Promise<() => void>;
    close: () => Promise<void>;
  };
  /** A folder the user picks, or null when they cancel. */
  pickFolder: () => Promise<string | null>;
  /** A file the user picks (a handoff note), or null when they cancel. */
  pickFile: () => Promise<string | null>;
  deepLinks: {
    current: () => Promise<string[] | null>;
    onOpen: (handler: (urls: string[]) => void) => Promise<() => void>;
  };
  notifications: {
    status: () => Promise<NotificationStatus>;
    requestPermission: () => Promise<NotificationStatus>;
    send: (notice: NativeNotice) => Promise<void>;
    onOpen: (handler: (target: NotificationTarget) => void) => Promise<() => void>;
    takeOpened: () => Promise<NotificationTarget | null>;
  };
  /** A hook event landed in the profile's `sessions/events/` (events.rs, debounced). Returns the unsubscribe. */
  sessions: { onChanged: (handler: () => void) => Promise<() => void> };
  /**
   * Something changed right in one of the folders (absolute paths): once for a burst of changes, and
   * never on a machine, where the caller's own look has to do. Returns the unsubscribe.
   */
  files: { onChanged: (folders: string[], handler: () => void) => Promise<() => void> };
  machines: MachineHost;
  /** The app's Dock icon: `badge(count)` shows the count, and 0 clears it. */
  dock: { badge: (count: number) => Promise<void> };
  terminal: TerminalHost;
  follow: ChatFollowHost;
  browser: BrowserHost;
  studioWindow: StudioWindowHost;
  /** Files dragged in from Finder: the webview never sees them, Tauri does. Returns the unsubscribe. */
  fileDrops: { onDrop: (handler: (drop: FileDrop) => void) => Promise<() => void> };
  /** The macOS pasteboard, through Rust: WKWebView refuses `navigator.clipboard` (SP-3). Paste
   * needs no seam: Cmd+V fires a paste event that xterm handles. */
  clipboard: { write: (text: string) => Promise<void> };
  /** A new text file in Downloads, through Rust: the webview cancels `<a download>`. Resolves its name. */
  downloads: { save: (name: string, text: string) => Promise<string> };
  /** Keep awake (CONTEXT.md): Rust's one `caffeinate` child, held and released by the app. */
  awake: { hold: () => Promise<void>; release: () => Promise<void> };
  voice: VoiceHost;
  updates: UpdateHost;
  /** Show the same native About panel as the macOS application menu. */
  menu: { about: () => Promise<void> };
  /** Relaunches the app on another profile (profile.rs): this window closes. */
  profiles: { switch: (name: string) => Promise<void> };
};
