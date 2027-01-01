# Reading long chats

Use the magnifier or Cmd+F in Chat. Find searches the conversation, including earlier pages, Markdown source and tool text. Enter moves forward and Shift+Enter moves back. The count wraps at either end. A short excerpt shows a match even when the text is inside a closed step. Escape closes Find.

The right margin shows the loaded turns. Hover or focus a mark to preview the prompt and reply. Long chats group turns into at most 45 marks. Move within a mark or use the arrow keys to visit individual turns. Use Up, Down, Home or End to choose a mark and Enter to jump. When a prompt scrolls above the window, the top line previews it. Click the prompt to jump back or use the chevron to read it without moving. Where you left off appears after your previous reading position when there is more to read.

Open Chat settings beside Find to change the reading width, text size, timestamps, turn stats, expansion of steps and thinking, or any of the three navigation aids. Smooth streaming text shades the newest words as they arrive and respects Reduce Motion. Expand a reply's token count to inspect its usage breakdown. Choose Enter or Cmd+Enter to send. Shift+Enter always inserts a line break. Spellcheck follows its own switch.

A Mermaid fence draws a diagram. Surround inline math with dollar signs or use a pair of dollar signs on each side of a display equation. Wrap lines on a code block applies to other blocks too. Widen table gives long cells room to scroll horizontally. The width choice applies to all tables in this profile on this device. Focus a link to inspect its destination. Open a local picture to enlarge it or open it in Files. Remote pictures stay links.

## Composer and side pane

Use **Optimize prompt** to review a rewrite before replacing a draft. **Dictation** lets you review text from Mac Dictation before inserting it. Type `$` to look up a skill, `@` for a bot or file and `/` for commands. **Set a goal** schedules reminders while this chat is open and idle. Leaving pauses the goal. Review the queue and resume it explicitly when you return.

In a bot's chat, **Read aloud** beside a reply reads it with a voice of macOS, and **Speak replies** in the tools menu reads each new one in that chat. Code blocks, tables and links are named. **Hands-free** in the same menu listens, sends after a pause, reads the reply and listens again. The bar over the message box says what it does now. Escape ends either. A prompt of the agent, and a yes or a short answer to its question, still need a click. Speech is turned into text on this Mac, for a language whose Dictation is downloaded ([ADR-0067](adr/0067-voice-on-this-mac.md)).

Open **More tools** for project sessions, memory, configured MCP servers and recent tool calls, a summary, side questions, artifacts and pins. A summary uses the last 24,000 characters of loaded prompts and replies. Side questions use the selected passage and side conversation. These requests and rewrites use a separate agent call. Memory settings apply to the note and vault search in this panel only.

**See all** opens the files and recorded previews for that reply. **Compare current checkout** opens the live Git comparison, which may have changed. Right-click the side pane tabs to switch between horizontal and vertical layouts.

## Guided check for #1760

Use an empty throwaway profile and an invented project for each agent. Keep credentials, real conversations and personal project files out of the record.

1. In a 108-turn chat, scroll up, select some text and load older messages. Confirm the same line stays in place. Find a word from turn 3 and step both ways. Open an edit, jump to a distant turn in the gutter and come back. The edit should remain open.
2. Follow a long reply, scroll up and use the sticky prompt. Return to the chat after a new reply and check the divider. Change width, size and the send shortcut, reload and try both send and newline.
3. Stream a table a row at a time, then Mermaid, math and a long code block. Confirm a partial row stays hidden, the final row appears, and wrapping, link preview and the image viewer work by keyboard.
4. Repeat in light and dark at 1280 px. With VoiceOver on, verify that one completed answer is announced once and loading older messages stays quiet. Check a permission or question card and switch back to an ended chat.

### Fixture record, 2026-12-26

| Agent | CLI fixture | Desktop fixture at 1280 by 800 |
| --- | --- | --- |
| Claude Code | Text delta and final assistant message shared an ID | Light and dark, Find, selected text, diff return, sticky jump, Mermaid, KaTeX, image, link focus, settings reload and accessible status passed |
| Codex | Text delta and completed agent item shared an ID | Same checks passed |
| Antigravity | Normalized host delta and final message shared an ID | Same checks passed |

The browser used isolated Chromium contexts with the desktop bridge and follow fakes. Loading the older prefix kept turn 101 at the same vertical position on all three fixtures (91 px for Claude Code and Codex, 71 px for Antigravity). Each earlier hit landed 84 px from the top. Widening a table took it from 800 px to 1232 px without widening the scroller. The accessibility tree exposed the completed reply as a status. The focused desktop case also checks one render of a settled paragraph over three streaming updates, Bot Home activity, a jump into closed work and the absence of duplicate announcements. The CLI case checks the 108-turn history against its last page, including a record larger than the 2 MiB initial read. A Codex fork still finds its earlier reply after the parent writes another 2 MiB.

Run the focused cases from the repository root.

```sh
pnpm exec vitest run apps/desktop/src/features/sessions/chat/ChatPanel.test.tsx -t chat_long_history
(cd rust && cargo test -p mesa-cli --test app chat_long_history)
```

The coordinator's guided checks with the owner on live accounts and spoken VoiceOver output are pending. These fixtures use no live agent account.

## On iPhone

Tap the magnifier beside Back to search the messages and work summaries on the phone. The arrows move between matches. Tap the pin in Find to narrow the results to pinned messages. The live view loads at most 20 recent replies.

Under a message, copy its Markdown, quote it into your current draft or pin it on this phone. On a reply, the code button switches between Markdown and formatted text. Hold Quote to open the line picker. The phone reconstructs code fences from the Mac's segments, so the original fence style and language tag can differ.

Open a work summary for its steps. Tap a command to read its output and, when available, its input. Edits remain visible when the summary closes; a command that failed folds with the rest, marked in red. Tap the plan to inspect its checklist. Step details travel only when opened. Model, time and token counts appear when the Structured session provides them.

Tap the session title to jump to a recent prompt. The list shows the latest recorded prompt first with a preview of its reply. An updated Mac includes slash commands as separate turns. Load earlier turns to include more of the live window. Tap Latest to follow new messages again.

With a Mac that offers full chat search, enter a term in Find and tap Search full chat. The Mac searches the same saved conversation as desktop Chat, including recorded work. It sends up to 15 matching passages per page, newest first. Long messages can have several passages marked Excerpt. Tap Older matches to read the next page. Pinned-only searches stay on this phone.

Tap an edit to preview the recorded patch. Tap Open current diff to see what has changed in Git now. The reply box keeps Files and Git within reach and collects saved prompts in a menu. Selecting a prompt inserts it into the draft without sending.
