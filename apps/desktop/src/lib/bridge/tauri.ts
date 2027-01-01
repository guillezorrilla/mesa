import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';
import { open } from '@tauri-apps/plugin-dialog';
import type { Bridge } from '../client';
import { fromBase64 } from './bytes';
import type { BrowserSelection, Platform, PreviewWants, UpdateStatus } from './platform';
import { macVoice } from './voice';

/** The real bridge: the Rust `run_mesa` command, which runs the mesa CLI here or on `machine`. */
export const tauriBridge =
  (machine?: string): Bridge =>
  (args, stdin, limitMs) =>
    invoke('run_mesa', { args, stdin, machine, limitMs });

const browserLifecycle = new Map<string, Promise<unknown>>();
function withBrowserLifecycle<T>(sessionId: string, task: () => Promise<T>): Promise<T> {
  const next = (browserLifecycle.get(sessionId) ?? Promise.resolve())
    .catch(() => undefined)
    .then(task);
  browserLifecycle.set(sessionId, next);
  void next
    .finally(() => {
      if (browserLifecycle.get(sessionId) === next) browserLifecycle.delete(sessionId);
    })
    .catch(() => undefined);
  return next;
}

/**
 * The real platform: Tauri's native dialogs, the Rust terminals, and the pasteboard. The terminals,
 * the chats and the news of the sessions are `machine`'s when given.
 */
export const tauriPlatform = (machine?: string): Platform => ({
  lifecycle: {
    onCloseRequested: (handler) =>
      getCurrentWindow().onCloseRequested((event) => {
        handler(event);
        // Unheard, Rust asks by itself, so a page that hangs keeps nobody in the app (quit.rs).
        void invoke('close_heard');
      }),
    close: () => getCurrentWindow().close(),
  },
  deepLinks: { current: getCurrent, onOpen: onOpenUrl },
  notifications: {
    status: () => invoke('notification_status'),
    requestPermission: () => invoke('notification_request_permission'),
    send: ({ id, title, body, sound, target }) =>
      invoke('notification_send', { id, title, body, sound, target, machine }),
    onOpen: (handler) =>
      listen('notification-open', (event) =>
        handler(event.payload as Parameters<typeof handler>[0]),
      ),
    takeOpened: () => invoke('notification_take_opened'),
  },
  sessions: {
    onChanged: (handler) =>
      machine
        ? listen<string>('machine://sessions', (event) => event.payload === machine && handler())
        : listen('sessions://changed', () => handler()),
  },
  files: {
    onChanged: async (folders, handler) => {
      const watchId = await invoke<string>('files_watch', { folders });
      const unlisten = await listen(`files://changed/${watchId}`, () => handler());
      return () => {
        unlisten();
        void invoke('files_unwatch', { watchId });
      };
    },
  },
  machines: {
    show: (name) => invoke('machine_show', { machine: name }),
    connect: (name) => invoke('machine_connect', { machine: name }),
    onStatus: (handler) =>
      listen<Parameters<typeof handler>[0]>('machine://status', (event) => handler(event.payload)),
    onVault: (handler) => listen<string>('machine://vault', (event) => handler(event.payload)),
    signIn: (name, agent) => invoke('sign_in_open', { machine: name, agent }),
    signInCode: (name, host, agree, more) =>
      invoke('code_sign_in_open', { machine: name, host, agree, more }),
    install: (name, cols, rows) => invoke('install_open', { machine: name, cols, rows }),
    welcome: (name, agent, cols, rows) =>
      invoke('welcome_open', { machine: name, agent, cols, rows }),
  },
  // An undefined count removes the badge.
  dock: { badge: (count) => getCurrentWindow().setBadgeCount(count || undefined) },
  profiles: { switch: (name) => invoke('profile_switch', { profile: name }) },
  pickFolder: async () => {
    const picked = await open({ directory: true });
    return typeof picked === 'string' ? picked : null;
  },
  pickFile: async () => {
    const picked = await open({ directory: false, multiple: false });
    return typeof picked === 'string' ? picked : null;
  },
  terminal: {
    open: (sessionId, cols, rows) => invoke('term_open', { sessionId, cols, rows, machine }),
    write: (termId, data) => invoke('term_write', { termId, data }),
    resize: (termId, cols, rows) => invoke('term_resize', { termId, cols, rows }),
    close: (termId) => invoke('term_close', { termId }),
    onData: (termId, listener) =>
      listen<string>(`term://data/${termId}`, (e) => listener(fromBase64(e.payload))),
    onExit: (termId, listener) => listen(`term://exit/${termId}`, () => listener()),
    ready: (termId) => invoke('term_ready', { termId }),
  },
  follow: {
    api: (command) => invoke('api_follow_open', { command }),
    open: (sessionId, count) => invoke('follow_open', { sessionId, count, machine }),
    onLine: (followId, listener) =>
      listen<string>(`follow://line/${followId}`, (e) => listener(e.payload)),
    onExit: (followId, listener) => listen(`follow://exit/${followId}`, () => listener()),
    ready: (followId) => invoke('follow_ready', { followId }),
    write: (followId, line) => invoke('follow_write', { followId, line }),
    close: (followId) => invoke('follow_close', { followId }),
  },
  browser: {
    owner: () => invoke('browser_owner'),
    open: (sessionId, url, bounds) =>
      withBrowserLifecycle(sessionId, () =>
        invoke('browser_open', { session: sessionId, url, ...bounds }),
      ),
    preview: (sessionId, page, bounds) =>
      withBrowserLifecycle(sessionId, () =>
        invoke('preview_open', { session: sessionId, page, ...bounds }),
      ),
    allow: (sessionId, folder) =>
      withBrowserLifecycle(sessionId, () =>
        invoke('preview_allow', { session: sessionId, folder }),
      ),
    previewState: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('preview_state', { session: sessionId })),
    onPreviewPage: (listener) =>
      listen<{ session: string; path: string }>('preview://page', (event) =>
        listener(event.payload),
      ),
    onWants: (listener) =>
      listen<{ session: string; wants: PreviewWants }>('preview://asks', (event) =>
        listener(event.payload),
      ),
    navigate: (sessionId, url) =>
      withBrowserLifecycle(sessionId, () =>
        invoke('browser_navigate', { session: sessionId, url }),
      ),
    bounds: (sessionId, bounds) =>
      withBrowserLifecycle(sessionId, () =>
        invoke('browser_bounds', { session: sessionId, ...bounds }),
      ),
    hide: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_hide', { session: sessionId })),
    show: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_show', { session: sessionId })),
    close: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_close', { session: sessionId })),
    probe: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_probe', { session: sessionId })),
    back: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_back', { session: sessionId })),
    forward: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_forward', { session: sessionId })),
    reload: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_reload', { session: sessionId })),
    pickStart: (sessionId) =>
      withBrowserLifecycle(sessionId, () => invoke('browser_pick_start', { session: sessionId })),
    pickResult: (sessionId) =>
      withBrowserLifecycle(sessionId, () =>
        invoke<BrowserSelection | null>('browser_pick_result', { session: sessionId }),
      ),
    onLoad: (listener) =>
      listen<{ session: string; url: string }>('browser://load', (event) =>
        listener(event.payload),
      ),
  },
  studioWindow: {
    open: () => {
      const side = window.open('about:blank');
      // A blank page is in quirks mode, which lays the app out differently, until a doctype is written.
      side?.document.write('<!doctype html><title>API Studio</title><body>');
      side?.document.close();
      return side;
    },
    onClosing: (handler) => listen('studio://closing', () => handler()),
    close: () => invoke('studio_window_close'),
    focus: (main) => invoke('studio_window_focus', { main }),
  },
  fileDrops: {
    // The webview's, not the window's: built with `unstable` (the Browser's child webviews), the
    // main page is a child webview too, and Tauri sends its drops to it alone. On macOS wry gives
    // AppKit points, already CSS pixels, though Tauri types them physical.
    onDrop: (handler) =>
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === 'drop')
          handler({ paths: payload.paths, x: payload.position.x, y: payload.position.y });
      }),
  },
  clipboard: { write: (text) => invoke('clipboard_write', { text }) },
  downloads: { save: (name, text) => invoke('download_save', { name, text }) },
  awake: { hold: () => invoke('awake_hold'), release: () => invoke('awake_release') },
  voice: macVoice,
  updates: {
    status: () => invoke('update_status'),
    onStatus: (listener) =>
      listen<UpdateStatus>('update://state', (event) => listener(event.payload)),
    check: () => invoke('update_check'),
    later: () => invoke('update_later'),
    install: () => invoke('update_install'),
    openPage: () => invoke('update_open_page'),
    quit: () => invoke('update_quit'),
  },
  menu: { about: () => invoke('show_about') },
});
