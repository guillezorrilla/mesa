//! Claude Code's dialog of several questions, or of one that takes several choices, driven through
//! its pane (docs/spikes/prompt-answers.md): a tab for each question, then a Submit step. Every key is
//! pressed only on a screen that was just read and is the one expected, as a key too many goes to
//! whatever is behind the dialog.

use crate::agents::reading::prompt_readers::{Asked, dialog_showing};
use crate::sessions::answer::questions::Reply;
use crate::sessions::window::tmux::Failed;

/// The pane a dialog is in.
pub trait Pane {
    fn press(&mut self, key: &str) -> Result<(), Failed>;
    /// Types `text`, then Enter.
    fn enter(&mut self, text: &str) -> Result<(), Failed>;
    fn read(&mut self) -> Result<String, Failed>;
    /// Lets the dialog draw before it is read again.
    fn pause(&mut self);
}

/// What the dialog shows: a question by its place, or the Submit step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Question(usize),
    Submit,
}

/// How many times a screen is read, 50 ms apart, before it is not the one expected.
const READS: usize = 60;

/// The dialog alone: what is under the pane's last rule.
fn dialog(tail: &str) -> String {
    let lines: Vec<&str> = tail.lines().collect();
    let rule = lines.iter().rposition(|l| l.starts_with("────"));
    lines[rule.map_or(0, |at| at + 1)..].join("\n")
}

/// `text` without its spaces, the bar before a wrapped question and the cursor, so that how the
/// pane wraps it does not matter.
fn squashed(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '│' | '❯'))
        .collect()
}

/// Which step of `questions` the pane shows; none when it shows no such dialog, or when two of
/// the questions read the same.
pub fn showing(tail: &str, questions: &[Asked]) -> Option<Step> {
    if !dialog_showing(tail) {
        return None;
    }
    let shown = squashed(&dialog(tail));
    if questions.len() > 1 && shown.contains("1.Submitanswers") {
        return Some(Step::Submit);
    }
    let shows = |q: &Asked| {
        let (text, label) = (squashed(&q.text), q.choices[0]["label"].as_str());
        let label = squashed(label.unwrap_or_default());
        let marks: &[&str] = if q.multi { &["[]", "[✔]"] } else { &[""] };
        marks
            .iter()
            .any(|mark| shown.contains(&format!("{text}1.{mark}{label}")))
    };
    let mut found = (0..questions.len()).filter(|at| shows(&questions[*at]));
    let at = found.next()?;
    found.next().is_none().then_some(Step::Question(at))
}

/// The dialog's row that starts with `start`, without the cursor, and whether that is on it.
fn row(tail: &str, start: &str) -> Option<(String, bool)> {
    dialog(tail).lines().find_map(|line| {
        let line = line.trim_start();
        let (line, on) = match line.strip_prefix('❯') {
            Some(rest) => (rest.trim_start(), true),
            None => (line, false),
        };
        line.starts_with(start).then(|| (line.to_owned(), on))
    })
}

/// Whether choice `n` of a question that takes several is ticked.
fn ticked(tail: &str, n: usize) -> Option<bool> {
    let (row, _) = row(tail, &format!("{n}. ["))?;
    Some(!row.starts_with(&format!("{n}. [ ]")))
}

/// Whether the cursor is on the button under the choices, Next or Submit.
fn on_button(tail: &str) -> bool {
    ["Next", "Submit"]
        .iter()
        .any(|b| row(tail, b).is_some_and(|(line, on)| on && line.trim_end() == *b))
}

/// Whether digits and arrows choose now: the cursor is on a choice, not in the typed answer's
/// field or on the button, where they do something else.
fn choosing(tail: &str) -> bool {
    let footer = tail.trim_end().lines().next_back().unwrap_or_default();
    footer.contains("to switch") || footer.contains("to toggle")
}

struct Drive<'a> {
    pane: &'a mut dyn Pane,
    questions: &'a [Asked],
}

/// Gives `replies` in the dialog, then sends it once every question has an answer: the places of
/// those that still have none, empty when it was sent.
pub fn give(
    pane: &mut dyn Pane,
    questions: &[Asked],
    replies: &[(usize, Reply)],
) -> Result<Vec<usize>, Failed> {
    let mut drive = Drive { pane, questions };
    for (at, reply) in replies {
        drive.go(Step::Question(*at))?;
        if questions[*at].multi {
            drive.tick(*at, reply)?;
        } else {
            drive.pick(*at, reply)?;
        }
    }
    drive.submit()
}

impl Drive<'_> {
    /// The screen once `is` holds of it.
    fn until(&mut self, is: impl Fn(&str) -> bool) -> Result<String, Failed> {
        for _ in 0..READS {
            let tail = self.pane.read()?;
            if is(&tail) {
                return Ok(tail);
            }
            self.pane.pause();
        }
        Err(Failed::new(
            "agent_unavailable",
            "the session's dialog did not follow; not every answer was given, so look at it in its pane",
        ))
    }

    /// Presses `key`, then waits until `is` holds of the screen.
    fn press(&mut self, key: &str, is: impl Fn(&str) -> bool) -> Result<String, Failed> {
        self.pane.press(key)?;
        self.until(is)
    }

    /// The step after question `at`.
    fn after(&self, at: usize) -> Step {
        if at + 1 < self.questions.len() {
            Step::Question(at + 1)
        } else {
            Step::Submit
        }
    }

    /// Goes to `step`, with the cursor on a choice there.
    fn go(&mut self, step: Step) -> Result<(), Failed> {
        let questions = self.questions;
        let place = |s: Step| match s {
            Step::Question(at) => at,
            Step::Submit => questions.len(),
        };
        let mut tail = self.until(|t| showing(t, questions).is_some())?;
        // At most every step once, and up from the button past the field on each.
        for _ in 0..(questions.len() + 1) * 3 {
            let Some(now) = showing(&tail, questions) else {
                break;
            };
            tail = if !choosing(&tail) {
                let was = tail.clone();
                self.press("Up", |t| showing(t, questions).is_some() && t != was)?
            } else if now == step {
                return Ok(());
            } else {
                let key = if place(now) < place(step) {
                    "Right"
                } else {
                    "Left"
                };
                self.press(key, |t| showing(t, questions).is_some_and(|s| s != now))?
            };
        }
        self.until(|t| choosing(t) && showing(t, questions) == Some(step))
            .map(|_| ())
    }

    /// One answer to a question that takes one, which moves on by itself.
    fn pick(&mut self, at: usize, reply: &Reply) -> Result<(), Failed> {
        let (questions, next) = (self.questions, self.after(at));
        let moved = |t: &str| showing(t, questions) == Some(next);
        match (&reply.text, reply.options.first()) {
            (Some(text), _) => {
                self.write(at, text)?;
                self.until(moved)?;
            }
            (None, Some(option)) => {
                self.press(&(option + 1).to_string(), moved)?;
            }
            (None, None) => {}
        }
        Ok(())
    }

    /// The choices of a question that takes several, ticked as `reply` has them, then its button.
    fn tick(&mut self, at: usize, reply: &Reply) -> Result<(), Failed> {
        let questions = self.questions;
        let field = questions[at].choices.len() + 1;
        for n in 1..=field {
            let want = if n == field {
                // Typed below, which ticks it.
                if reply.text.is_some() {
                    continue;
                }
                false
            } else {
                reply.options.contains(&(n - 1))
            };
            let tail = self.until(|t| ticked(t, n).is_some())?;
            if ticked(&tail, n) != Some(want) {
                self.press(&n.to_string(), |t| ticked(t, n) == Some(want))?;
            }
        }
        if let Some(text) = &reply.text {
            self.write(at, text)?;
            self.until(on_button)?;
        } else if questions.len() == 1 {
            self.press("Right", on_button)?;
        } else {
            let next = self.after(at);
            self.press("Right", |t| showing(t, questions) == Some(next))?;
            return Ok(());
        }
        // One question's button sends it, and the dialog is gone.
        let next = (questions.len() > 1).then(|| self.after(at));
        self.press("Enter", |t| showing(t, questions) == next)?;
        Ok(())
    }

    /// `text` typed in question `at`'s field in place of what was there, then Enter.
    fn write(&mut self, at: usize, text: &str) -> Result<(), Failed> {
        let start = format!("{}. ", self.questions[at].choices.len() + 1);
        let in_field = |t: &str| !choosing(t) && row(t, &start).is_some_and(|(_, on)| on);
        let mut tail = self.pane.read()?;
        for _ in 0..=self.questions[at].choices.len() {
            if in_field(&tail) {
                break;
            }
            let was = tail.clone();
            tail = self.press("Down", |t| t != was)?;
        }
        self.until(in_field)?;
        self.press("C-u", |t| {
            in_field(t) && row(t, &start).is_some_and(|(line, _)| line.contains("Type something"))
        })?;
        self.pane.enter(text)
    }

    /// Sends the dialog once nothing is left open, and gives what is.
    fn submit(&mut self) -> Result<Vec<usize>, Failed> {
        let questions = self.questions;
        if questions.len() == 1 {
            return Ok(Vec::new());
        }
        self.go(Step::Submit)?;
        let tail = self.pane.read()?;
        let open = |q: &Asked| {
            let start = format!("{}:", q.header);
            row(&tail, &start).is_some_and(|(line, _)| line[start.len()..].trim() == "Not answered")
        };
        let left: Vec<usize> = (0..questions.len())
            .filter(|at| open(&questions[*at]))
            .collect();
        if left.is_empty() {
            self.press("1", |t| showing(t, questions).is_none())?;
        }
        Ok(left)
    }
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
