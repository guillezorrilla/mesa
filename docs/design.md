# One design for the app

How a dialog, a setup, a settings page and a state look and behave in `apps/desktop` (#1616). Start a new screen from these parts. A screen may differ where its own job differs: say why, here or in the check's list. `pnpm check:design` fails CI on what a script can see.

## Dialogs

- `ActionDialog` is the frame: title, one line of description, fields, buttons. It scrolls between title and buttons, with a line there only while something is hidden, and asks before typed text is dropped.
- Four sizes, by `size`: `small` a question or a short form, `medium` a form or a list, `large` something to read, `window` a workspace. No `sm:max-w-*` by hand.
- Buttons, from the left: a note or a third way (`aside`: Delete, Back), then the way out (outline), then the one main action.
- What cannot be undone for someone else, or drops a sign-in, asks first and says what stops working.
- A dialog that cannot use the frame builds on `DialogContent` and joins the list in `scripts/check-design.sh` with its reason.

## Words

| Word | When |
| --- | --- |
| Cancel | leaves, and drops what was filled in |
| Close | leaves something that was only read |
| Done | it is finished, or was saved as you went |
| Not now | puts off an offer |
| Skip | leaves out one step of a setup |
| Back | the step before |
| Try again | reads or does again what failed. A crew's Retry here and Retry fresh start a worker again, which is another thing |

Titles and headings are in sentence case, with no uppercase letters by style. Exception: the room signs of the Office, which are drawn as pixel signs.

## Setups

- The parts are listed under each other with one open (`StepStack`, `StepSection`): a done part has a check, a later one is closed until its turn.
- A setup, and anything that keeps track of something, passes `setup`: Escape and a click outside never close it. Its X and its Cancel do, and ask first when something would be lost (`useTypedGuard`).
- A key or a token is never kept to pick a setup up later, so Slack and the bucket start again.
- Exception: the company guide keeps its list at the left, since its steps are done by several people over days.

## Settings

- `SettingSection` holds `SettingRow`s in one group with dividers; what is true of the whole section is its `note`, under the group.
- A change is saved at once. Escape in a changed text puts it back, and the next one closes the window.

## States

| State | Part |
| --- | --- |
| Reading, nothing to show yet | `WorkingState` for a pane, `Working` for a part of it, a `Muted` line in a small spot |
| Something runs, in a button or beside its words | `Spinner` |
| Empty | `CenteredState`: icon, title, one line, what to do |
| A whole pane failed | `RetryState` |
| A part of a page failed, or a warning | `RetryAlert`, `Notice` |
| A field or an action was refused | `ErrorLine` |

A failure is said once, in place, with its reason, and Try again where trying again can help.
