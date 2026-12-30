# ADR-0065: API Studio's own window is drawn by the main page

Status: accepted
Date: 2026-12-30

## Context

Issue #1954 lets a person move API Studio to one separate Mac window and back. A request under way, an open protocol connection, unsaved edits, response history and an Ask AI conversation must survive both moves, with nothing sent twice. Only Mesa's own page may call native commands (ADR-0056).

Two shapes were compared. A second app in the new window, given a copy of the state, cannot take over a send or a connection that is under way, would run every background read twice, and would need native commands for a second webview. A window the main page opens and draws in keeps one React tree, one set of calls and one webview with commands.

## Decision

- The main page calls `window.open('about:blank')`. Rust (`studio_window.rs`) answers with one window labelled `api-studio`, and refuses any other address and a second window. That window may go to no other page.
- Studio stays in the main page's React tree. Its DOM is one stable element, moved between the two documents (`SideWindow`), so nothing is copied, saved or started again. Its menus, dialogs and toasts move with it.
- `joinWindow` makes the blank document fit for that: Mesa's stylesheets, theme and text size are mirrored, its elements are made by the main document so `instanceof` holds, and `document.activeElement` follows the window that has the keyboard, which Radix reads.
- The page writes a doctype first, as a blank page is in quirks mode, which lays the app out differently.
- The window's close button asks the main page to take Studio back. A close while the window still opens ends the opening. If the page does not answer in 3 seconds the window closes anyway: Studio's state is in the main page, not in the window.
- `main_only` and the capability still name the main webview alone, and Studio's calls are made there. The window has a message channel of its own, as wry takes a shared one from Mesa's page when the window ends.

## Trust

The window shares the main page's origin and script realm, so it is trusted app content, not a sandbox. WebKit gives it the main webview's `ipc://` handler, so a script running in it could call commands as Mesa's page can: `main_only` does not stop it, checked in a real WebKit on 2026-12-30. It is safe because only Mesa's code draws in it and it cannot navigate. HTML previews and web pages stay in their own webviews, which reach no command.

## Consequences

- Global shortcuts such as Command K work in Mesa's window only.
- With a dialog open in each window, Escape may be ignored by the one opened first until the other closes.
- WebKit may slow the page's timers while Mesa's window is minimized or fully covered.
- The native title bar follows the system's appearance, not Mesa's theme.
- Where Studio is does not outlive a restart: Mesa opens with it embedded.

## Evidence

`apps/desktop/src-tauri/tests/studio_window` runs the opening, the refusals, the move and the return in a real WebKit. The journeys are in `apps/desktop/src/app/journeys/apiStudioWindow.test.tsx`. In the real app on 2026-12-30 a request that took 8 seconds was sent, Studio was moved out while it ran, and the answer arrived there with one request at the server.
