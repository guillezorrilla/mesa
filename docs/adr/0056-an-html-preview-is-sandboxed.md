# ADR-0056: An HTML preview is sandboxed

Status: accepted
Date: 2026-12-24

## Context

An agent writes a report or a prototype as an HTML file, and the person wants to see it beside the session (#1400). The page is not Mesa's and not to be trusted: its scripts run, and it may have been written from text a stranger sent. It must not reach Mesa's commands, the profile, or files it was not given.

Three ways to show it were weighed. An `iframe` in Mesa's own page shares the process and the window's content policy with the app. A `file://` page in a native view reads whatever WebKit is told it may, by folder, with nothing asked. A native view on a scheme of its own puts every single file through Mesa.

## Decision

**A native view of its own, on the scheme `mesa-preview`.** It takes the place of the session's browser view. Its address is `mesa-preview://<session>/<path in the checkout>`, and it is answered only in the view it was opened in.

**Core decides every file.** `mesa files preview <project> <path> --asset <file>` gives a file in the page's own folder or below it. One elsewhere in the checkout is answered with the folder to ask about; the person is asked once for each folder in a preview's life, and `--allow` names what they allowed. Hidden files and folders, links that lead out, and anything outside the checkout are refused and never asked about. The app holds no rule of its own.

**No command for any webview but the main one.** Tauri counts a page on a scheme the app registers as one of the app's own, and an app's own commands are not checked against a capability. A preview would therefore have reached all of them. `main_only` wraps the whole command handler and refuses every webview not labelled `main`, whatever its address. Tauri's plugin commands are kept to `main` by the capability file.

**No network.** Each answer carries a content policy with no `http`, `https` or `ws` address, and no forms. A content policy does not cover everything, so `offline.rs` closes the rest in the view before its page can run:

- WebRTC, `<link rel=preconnect>` and WebTransport, by WebKit's own switches, which are not in its public headers.
- `<link rel=dns-prefetch>`, whose lookup alone can carry data out in a name. It has no switch that works, but WebKit leaves it out in a view that has a proxy, so the view is given one that is not there.

If any of these cannot be set, Mesa does not show the page. The proxy needs macOS 14, so on macOS 13 there is no HTML preview. A page that needs a library from a CDN shows without it.

**Nothing kept, nothing downloaded, no windows.** The view is incognito, refuses downloads and new windows, and moves only within its own preview. A link out tells the app, which asks before it opens the address by the web link setting.

## Evidence

- Tauri 2.11.6 on 2026-12-24: `is_local_url` is true for a registered scheme, and the ACL is skipped for a local page's custom command. The test in `main_only.rs` sends the request a page would, with the right invoke key, from a preview's address, a web page's and Mesa's own: only the main webview gets an answer.
- `rust/mesa-cli/tests/app_files_preview.rs` asks for files above the folder, outside the checkout, hidden, and through a link.
- `preview.rs` tests that a view gets only its own preview's files, that a folder is asked about once, and that every answer, a refusal too, carries the policy.

These prove what Mesa hands out and refuses, not what WebKit does with it. `apps/desktop/src-tauri/tests/hostile_preview` does: a real WebKit view, in a window that is not shown, runs a page that tries each way to the network, to Mesa's commands and to files it was not given. It passes only when nothing arrived at a local port and no command ran, and it fails when any one of WebRTC's switch, preconnect's, the content policy or `main_only` is taken out.

By hand on macOS 27.2 on 2026-12-24, in a throwaway Tauri app with the same modules:

| It tried | What happened |
| --- | --- |
| A file above its folder, plain and with encoded slashes | refused; the plain one asked about its folder |
| Another session's preview, `file://`, the app's own page | blocked |
| `run_mesa` and a Tauri plugin command, with the key Tauri gives every view | refused, the command never ran |
| `ipc://` by `fetch`, and the native message handler | blocked, nothing ran |
| `fetch`, XHR, beacon, web socket, frame, image, stylesheet, worker, form to the listener | nothing arrived |
| WebRTC to the listener | packets arrived, which is why it is now off; then nothing, from an `iframe` too |
| `<link rel=preconnect>` to the listener | it connected, which is why it is now off; then nothing |
| `<link rel=dns-prefetch>`, read in the log of macOS's resolver | the name was looked up, also with WebKit's DNS prefetch preference off; with the proxy, no lookup |
| A download of its own file and of a `blob:` | no file |
| A new window, and going to a web address | no window, the page stayed, the person was asked |
| Reading what it stored, in a second preview | nothing kept |

The signed, packaged app was not tried, nor a macOS before 27: WebKit's sources for macOS 14 and 15 name the same switches.

## Consequences

- A new webview gets no Mesa command by default.
- Fonts, scripts and styles from the web do not load in a preview.
