// A notice: what a push carries for the phone (#1016), sealed Mac to phone like a box but outside
// the mailbox, so it has no seq. The broker sends it as the push's `n` without opening it; the
// phone's Notification Service Extension (apps/mobile/targets/notifications) opens it and shows
// `title` and `body` in place of the fixed alert, with `session` in the notification's userInfo so
// a tap can open it. vectors.json holds one for the extension's tests.

/** What a push says when the notice does not open, and which kind the broker is told. */
export type NoticeKind = 'input' | 'finished';
