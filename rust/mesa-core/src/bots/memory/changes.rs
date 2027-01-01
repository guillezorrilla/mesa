//! One change of a memory and its Undo, over the note's text: which whole lines went, what stands in
//! their place, and where each one was.

use serde_json::{Value, json};

use crate::bots::note::text::{self, MEMORY};

/// Lines that go together: taken out when every one of them is still there word for word.
#[derive(Debug, PartialEq)]
pub(crate) struct Step {
    /// `edited` and `removed` by a person or the bot; `merged`, `replaced` and `moved` by a tidy-up.
    pub how: &'static str,
    pub took: Vec<String>,
    /// The line in their place, where the last of them was.
    pub gave: Option<String>,
    /// The line of the memory that replaced them, which has to be there still.
    pub by: Option<String>,
}

/// The lines of the memory in `body`, each whole: with the indented lines under it.
pub(crate) fn lines(body: &str) -> Vec<String> {
    let pieces = text::pieces(body, MEMORY);
    let fact = |piece: &String| piece.strip_prefix("- ").map(str::to_owned);
    pieces.iter().filter_map(fact).collect()
}

fn bullet(line: &str) -> String {
    format!("- {line}")
}

/// `steps` made to the memory in `body`: what was taken and what was given, as the log keeps them.
/// A step that no longer fits the memory is left out.
pub(crate) fn apply(body: &mut String, steps: &[Step]) -> (Vec<Value>, Vec<Value>) {
    let mut pieces: Vec<Option<String>> =
        text::pieces(body, MEMORY).into_iter().map(Some).collect();
    let before = pieces.clone();
    let above = |at: usize| {
        let mut facts = before[..at].iter().rev().flatten();
        facts.find_map(|piece| piece.strip_prefix("- ").map(str::to_owned))
    };
    let (mut took, mut gave) = (Vec::new(), Vec::new());
    for step in steps {
        let mut at: Vec<usize> = Vec::new();
        for line in &step.took {
            let line = bullet(line);
            let free = |i: &usize| !at.contains(i) && pieces[*i].as_ref() == Some(&line);
            at.extend((0..pieces.len()).find(free));
        }
        let stays = |by: &String| pieces.contains(&Some(bullet(by)));
        if at.len() < step.took.len() || !step.by.as_ref().is_none_or(stays) {
            continue;
        }
        let to = step.gave.as_ref().or(step.by.as_ref());
        for (line, i) in step.took.iter().zip(&at) {
            let mut entry = json!({"text": line, "how": step.how, "at": i});
            for (key, value) in [("after", above(*i)), ("to", to.cloned())] {
                if let Some(value) = value {
                    entry[key] = json!(value);
                }
            }
            took.push(entry);
            pieces[*i] = None;
        }
        if let (Some(line), Some(last)) = (&step.gave, at.iter().max()) {
            pieces[*last] = Some(bullet(line));
            gave.push(json!(line));
        }
    }
    took.sort_by_key(|entry| entry["at"].as_u64());
    for entry in took.iter_mut().filter_map(Value::as_object_mut) {
        entry.shift_remove("at");
    }
    if !took.is_empty() {
        let kept: Vec<String> = pieces.into_iter().flatten().collect();
        text::set_pieces(body, MEMORY, &kept);
    }
    (took, gave)
}

/// Puts back what `change` took, each line under the one it was under, else by its date. A line it
/// gave that was changed since is the person's and stays: false when nothing else was to be undone.
pub(crate) fn undo(body: &mut String, change: &Value) -> bool {
    let mut pieces = text::pieces(body, MEMORY);
    let all = |key: &str| change[key].as_array().cloned().unwrap_or_default();
    let gave = all("gave");
    let given: Vec<usize> = gave
        .iter()
        .filter_map(|line| {
            let line = bullet(line.as_str()?);
            pieces.iter().rposition(|piece| *piece == line)
        })
        .collect();
    if given.len() < gave.len() && change["how"] != "tidied" {
        return false;
    }
    let mut at = 0;
    pieces.retain(|_| {
        at += 1;
        !given.contains(&(at - 1))
    });
    for entry in all("took") {
        let line = entry["text"].as_str().unwrap_or_default();
        let at = match entry["after"].as_str().map(bullet) {
            None => first(&pieces),
            Some(above) => match pieces.iter().position(|piece| *piece == above) {
                Some(at) => at + 1,
                None => by_date(&pieces, line),
            },
        };
        pieces.insert(at, bullet(line));
    }
    text::set_pieces(body, MEMORY, &pieces);
    true
}

fn first(pieces: &[String]) -> usize {
    let fact = pieces.iter().position(|piece| piece.starts_with("- "));
    fact.unwrap_or(pieces.len())
}

/// Before the first line that is newer than `line`.
fn by_date(pieces: &[String], line: &str) -> usize {
    let day = |line: &str| text::parts(line).0.map(str::to_owned);
    let Some(own) = day(line) else {
        return pieces.len();
    };
    let newer = |piece: &String| {
        let other = piece.strip_prefix("- ").and_then(day);
        other.is_some_and(|other| other > own)
    };
    pieces.iter().position(newer).unwrap_or(pieces.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "# scout\n\n## Memory\n\nMine:\n- 2026-01-01: feet\n- 2026-01-02: ferry at 9\n  from pier 2\n- 2026-01-03: metres\n- 2026-01-04: ferry at 9\n\n## Notes\n\nkept\n";

    fn step(how: &'static str, took: &[&str], gave: Option<&str>, by: Option<&str>) -> Step {
        Step {
            how,
            took: took.iter().map(|line| (*line).to_owned()).collect(),
            gave: gave.map(str::to_owned),
            by: by.map(str::to_owned),
        }
    }

    fn change(took: Vec<Value>, gave: Vec<Value>) -> Value {
        json!({"how": "tidied", "took": took, "gave": gave})
    }

    fn tidy() -> [Step; 2] {
        let ferry = [
            "2026-01-02: ferry at 9\n  from pier 2",
            "2026-01-04: ferry at 9",
        ];
        [
            step(
                "merged",
                &ferry,
                Some("2026-01-04: ferry at 9, pier 2"),
                None,
            ),
            step(
                "replaced",
                &["2026-01-01: feet"],
                None,
                Some("2026-01-03: metres"),
            ),
        ]
    }

    #[test]
    fn a_tidy_up_is_undone_to_the_letter() {
        let mut body = BODY.to_owned();
        let (took, gave) = apply(&mut body, &tidy());
        assert_eq!(
            lines(&body),
            ["2026-01-03: metres", "2026-01-04: ferry at 9, pier 2"]
        );
        assert!(body.contains("Mine:\n- ") && body.ends_with("## Notes\n\nkept\n"));
        assert!(undo(&mut body, &change(took, gave)));
        assert_eq!(body, BODY);
    }

    #[test]
    fn what_a_person_changed_meanwhile_wins() {
        let mut body = BODY.replace("- 2026-01-03: metres", "- 2026-01-03: fathoms");
        let edited = body.clone();
        let (took, _) = apply(&mut body, &tidy()[1..]);
        assert!(took.is_empty() && body == edited);

        let (took, gave) = apply(&mut body, &tidy());
        assert_eq!(took.len(), 2);
        body = body.replace("ferry at 9, pier 2", "ferry at 10");
        assert!(undo(&mut body, &change(took, gave)));
        let all = lines(&body);
        assert!(
            all.iter().any(|line| line.ends_with("ferry at 10")),
            "{all:?}"
        );
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn an_edit_changed_since_is_not_undone() {
        let mut body = BODY.to_owned();
        let edit = step(
            "edited",
            &["2026-01-01: feet"],
            Some("2026-01-01: yards"),
            None,
        );
        let (took, gave) = apply(&mut body, &[edit]);
        let mut change = change(took, gave);
        change["how"] = json!("edited");
        let mut other = body.replace("yards", "miles");
        assert!(!undo(&mut other, &change));
        assert!(undo(&mut body, &change));
        assert_eq!(body, BODY);
    }
}
