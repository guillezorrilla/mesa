# Chat and Terminal

Search a long conversation, open a tool call and inspect the file edits. Switch to Terminal when you want to drive the agent directly.

## Inspect the work

Use the Chat and Terminal controls or Cmd+Shift+J. If the agent is busy, wait for the turn to finish or confirm the interruption. In Chat, expand a group of steps, then a command to inspect the input and output the agent recorded. Review file changes in the side pane.

While the agent works, its updates appear between the steps, each command says what it is for and a timer runs until the turn ends. Select a file a step read or changed to open it beside the chat.

## Check queued messages

Open **Session actions** to check messages waiting for an agent hook. You can remove a message before delivery. If you see **Check delivery**, inspect the conversation before sending again.

Messages and worker reports leave your Terminal draft untouched. Supported Codex terminals can receive messages while idle. Update the session hooks for delivery during a turn.

## Keep your place

Pin a message, quote the part you want to change or edit a queued prompt before delivery. Drafts and attachments stay with their session. On supported turns, start a new session from that point.

## Search and navigate

Use the magnifier or Cmd+F in Chat. Find searches the conversation, including earlier pages, Markdown source and tool text. Enter moves forward and Shift+Enter moves back. The count wraps at either end. A short excerpt shows a match even when the text is inside a closed step. Escape closes Find.

The right margin shows the loaded turns. Hover or focus a mark to preview the prompt and reply. Long chats group turns into at most 45 marks. Move within a mark or use the arrow keys to visit individual turns. Use Up, Down, Home or End to choose a mark and Enter to jump. When a prompt scrolls above the window, the top line previews it. Click the prompt to jump back or use the chevron to read it without moving. Where you left off appears after your previous reading position when there is more to read.

Open Chat settings beside Find to change the reading width, text size, timestamps, turn stats, expansion of steps and thinking, or any of the three navigation aids. Smooth streaming text shades the newest words as they arrive and respects Reduce Motion. Expand a reply's token count to inspect its usage breakdown. Choose Enter or Cmd+Enter to send. Shift+Enter always inserts a line break. Spellcheck follows its own switch.

A Mermaid fence draws a diagram. Surround inline math with dollar signs or use a pair of dollar signs on each side of a display equation. Wrap lines on a code block applies to other blocks too. Widen table gives long cells room to scroll horizontally. The width choice applies to all tables in this profile on this device. Focus a link to inspect its destination. Open a local picture to enlarge it or open it in Files. Remote pictures stay links.

## Composer and side pane

Use **Optimize prompt** to review a rewrite before replacing a draft. **Dictation** lets you review text from Mac Dictation before inserting it. Type `$` to look up a skill, `@` for a bot or file and `/` for commands. **Set a goal** schedules reminders while this chat is open and idle. Leaving pauses the goal. Review the queue and resume it explicitly when you return.

In a bot's chat, **Read aloud** beside a reply reads it with a voice of macOS, and **Speak replies** in the tools menu reads each new one in that chat. Code blocks, tables and links are named. **Hands-free** in the same menu listens, sends after a pause, reads the reply and listens again. The bar over the message box says what it does now. Escape ends either. A prompt of the agent, and a yes or a short answer to its question, still need a click. Speech is turned into text on this Mac, for a language whose Dictation is downloaded ([ADR-0067](adr/0067-voice-on-this-mac.md)).

Open **More tools** for project sessions, memory, configured MCP servers and recent tool calls, a summary, side questions, artifacts and pins. A summary uses the last 24,000 characters of loaded prompts and replies. Side questions use the selected passage and side conversation. These requests and rewrites use a separate agent call. Memory settings apply to the note and vault search in this panel only.

**See all** opens the files and recorded previews for that reply. **Compare current checkout** opens the live Git comparison, which may have changed. Right-click the side pane tabs to switch between horizontal and vertical layouts.
