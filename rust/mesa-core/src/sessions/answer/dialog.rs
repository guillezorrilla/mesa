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
    fn type_text(&mut self, text: &str) -> Result<(), Failed>;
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
        return remaining(tail, questions).map(|_| Step::Submit);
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
    let dialog = dialog(tail);
    let mut rows = dialog.lines().filter_map(|line| {
        let line = line.trim_start();
        let (line, on) = match line.strip_prefix('❯') {
            Some(rest) => (rest.trim_start(), true),
            None => (line, false),
        };
        line.starts_with(start).then(|| (line.to_owned(), on))
    });
    let first = rows.next()?;
    rows.next().is_none().then_some(first)
}

/// Each question needs its own readable summary row, even when the pane capture is short.
fn remaining(tail: &str, questions: &[Asked]) -> Option<Vec<usize>> {
    let (button, _) = row(tail, "1. Submit answers")?;
    if button.trim_end() != "1. Submit answers" {
        return None;
    }
    let mut left = Vec::new();
    let mut used = std::collections::HashSet::new();
    for (at, q) in questions.iter().enumerate() {
        if q.header.trim().is_empty() {
            return None;
        }
        let start = format!("{}:", q.header);
        let (line, _) = row(tail, &start)?;
        match line[start.len()..].trim() {
            // A narrow pane can wrap "Not answered" after the first word.
            "" | "Not" => return None,
            "Not answered" => left.push(at),
            _ => {}
        }
        if !used.insert(line) {
            return None;
        }
    }
    Some(left)
}

/// Whether choice `n` of a question that takes several is ticked.
fn ticked(tail: &str, n: usize) -> Option<bool> {
    let (row, _) = row(tail, &format!("{n}. ["))?;
    match row.split_once('[')?.1.split_once(']')?.0 {
        " " => Some(false),
        "✔" => Some(true),
        _ => None,
    }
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
    fn go(&mut self, step: Step) -> Result<String, Failed> {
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
                self.press("Up", |t| showing(t, questions) == Some(now) && t != tail)?
            } else if now == step {
                return Ok(tail);
            } else {
                let (key, next) = if place(now) < place(step) {
                    ("Right", self.after(place(now)))
                } else {
                    ("Left", Step::Question(place(now) - 1))
                };
                self.press(key, |t| showing(t, questions) == Some(next))?
            };
        }
        self.until(|t| choosing(t) && showing(t, questions) == Some(step))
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
        let here = |t: &str| showing(t, questions) == Some(Step::Question(at));
        let label = if questions.len() == 1 {
            "Submit"
        } else {
            "Next"
        };
        let button = |t: &str| {
            here(t) && row(t, label).is_some_and(|(line, on)| on && line.trim_end() == label)
        };
        let choice = |t: &str| here(t) && choosing(t);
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
            let tail = self.until(|t| choice(t) && ticked(t, n).is_some())?;
            if ticked(&tail, n) != Some(want) {
                self.press(&n.to_string(), |t| choice(t) && ticked(t, n) == Some(want))?;
            }
        }
        if let Some(text) = &reply.text {
            self.write(at, text)?;
            self.until(button)?;
        } else if questions.len() == 1 {
            self.press("Right", button)?;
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
        let questions = self.questions;
        let here = |t: &str| showing(t, questions) == Some(Step::Question(at));
        let start = format!("{}. ", questions[at].choices.len() + 1);
        let in_field =
            |t: &str| here(t) && !choosing(t) && row(t, &start).is_some_and(|(_, on)| on);
        let mut tail = self.until(here)?;
        for _ in 0..=questions[at].choices.len() {
            if in_field(&tail) {
                break;
            }
            tail = self.press("Down", |t| here(t) && t != tail)?;
        }
        self.until(in_field)?;
        self.press("C-u", |t| {
            in_field(t) && row(t, &start).is_some_and(|(line, _)| line.contains("Type something"))
        })?;
        self.pane.type_text(text)?;
        self.until(in_field)?;
        self.pane.press("Enter")
    }

    /// Sends the dialog once nothing is left open, and gives what is.
    fn submit(&mut self) -> Result<Vec<usize>, Failed> {
        let questions = self.questions;
        if questions.len() == 1 {
            return Ok(Vec::new());
        }
        let tail = self.go(Step::Submit)?;
        let left = remaining(&tail, questions)
            .ok_or_else(|| Failed::new("agent_unavailable", "cannot read the answer summary"))?;
        if left.is_empty() {
            self.press("1", |t| showing(t, questions).is_none())?;
        }
        Ok(left)
    }
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
