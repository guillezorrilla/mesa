# ADR-0067: Voice in a bot's chat stays on the Mac, and never approves

Status: accepted
Date: 2027-01-01

## Context

The owner asked to hear a bot's replies and to talk with it hands-free, in the desktop app only, with nothing sent to a new service. What the app called Dictation was a text field: the person presses macOS's own Dictation shortcut in it, and Mesa hears nothing. macOS gives an app no way to start that Dictation, so hands-free needs a listener of its own.

Checked on macOS 27.2, 2027-01-01, in a throwaway program that asked for no permission:

| Question | Answer |
| --- | --- |
| Does `SFSpeechRecognizer` work on the device alone? | `supportsOnDeviceRecognition` is true for a language whose Dictation is downloaded (English there) and false for another (Spanish there) |
| Can a WKWebView speak with no click before? | Yes, `speechSynthesis` started and ended |

## Decision

- **Reading aloud uses the web view's `speechSynthesis`,** which is macOS's own voices. When the list of voices has one that is not on the Mac, Mesa picks one that is.
- **Listening is native and on the device or not at all.** `listen.rs` gives the microphone to `SFSpeechRecognizer` with `requiresOnDeviceRecognition`, and refuses a Mac or a language without it before it asks for anything. The web view's own speech recognition is not used: it does not promise that.
- **All of it is off until the person turns it on.** macOS asks for the microphone and for speech recognition at the first hands-free, not before. Speak replies is kept for its chat; hands-free is not kept and ends with the chat.
- **The microphone is on only while it listens.** It is off while the agent works and while a reply is read, so Mesa does not hear itself. Escape, a hidden window and a locked Mac end hands-free. The lock is also heard in Rust from the app's start, which stops the microphone and starts none while locked, whatever the page does.
- **Voice sends messages and nothing else.** A permission prompt or a question of the agent stops the listening until it is answered by a click. What starts with a yes, and a short answer to a reply that asks something, is left in the message box for the person to send: a word misheard must not approve.

## Alternatives

- Recognition on Apple's servers, which `SFSpeechRecognizer` uses by default. It knows more languages and sends the sound away.
- A speech model that Mesa ships. It would work in every language, and adds hundreds of megabytes and a download for what macOS has.
- A `mesa` command. The microphone, the voices and the chat are the window's; the core has nothing to decide, so there is none.

## Consequences

The app's signature has one more entitlement, `com.apple.security.device.audio-input`, and its Info.plist says why it listens. macOS's own question about speech recognition says that speech may go to Apple, which is its fixed text; Mesa's line under it says that recognition runs on this Mac. Hands-free is not there in a language whose Dictation was never downloaded.
