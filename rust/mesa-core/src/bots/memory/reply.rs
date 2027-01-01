//! What an agent proposes for a memory, read and checked: the reply has to say where every line
//! goes, and one that does not is refused whole.

use serde_json::{Value, json};

use crate::bots::memory::changes::Step;
use crate::bots::note::memory::FACT_CHARS;
use crate::bots::note::text;
use crate::cli::output::Failure;
use crate::shared::formats::js_json::object_in;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list::parsed;

/// A line of the memory as the agent was shown it, by its number from 1.
pub(crate) struct Line {
    pub text: String,
    /// It stays as it is: a person wrote it without a date, or brought it back with Undo.
    pub fixed: bool,
}

fn schema() -> S {
    let numbers = || def(list(PosInt), json!([]));
    let merge = obj(vec![
        ("lines", Items(Box::new(PosInt), 2, usize::MAX)),
        ("text", filled(FACT_CHARS)),
    ]);
    let replaced = obj(vec![("line", PosInt), ("by", PosInt)]);
    obj(vec![
        ("keep", numbers()),
        ("merge", def(list(merge), json!([]))),
        ("replaced", def(list(replaced), json!([]))),
        ("move", numbers()),
    ])
}

fn refused(why: String) -> Failure {
    Failure::internal(format!("the tidier memory was refused: {why}"))
}

fn number(value: &Value) -> usize {
    value.as_u64().unwrap_or_default() as usize
}

fn numbers(value: &Value) -> Vec<usize> {
    value.as_array().into_iter().flatten().map(number).collect()
}

/// The steps that `answer` asks for over `lines`, of which it moves at most `most`; or why it is
/// refused.
pub(crate) fn read(answer: &str, lines: &[Line], most: usize) -> Result<Vec<Step>, Failure> {
    let said = object_in(answer).ok_or_else(|| refused("it is no JSON object".into()))?;
    let said = parsed(&schema(), &said, "the reply").map_err(|failure| refused(failure.message))?;
    let each = |key: &str| said[key].as_array().cloned().unwrap_or_default();
    let (keep, moved) = (numbers(&said["keep"]), numbers(&said["move"]));
    let mut all = [keep.clone(), moved.clone()].concat();
    for merge in each("merge") {
        all.extend(numbers(&merge["lines"]));
    }
    all.extend(each("replaced").iter().map(|one| number(&one["line"])));
    for n in 1..=lines.len() {
        match all.iter().filter(|other| **other == n).count() {
            1 => {}
            0 => return Err(refused(format!("it does not say where line {n} went"))),
            _ => return Err(refused(format!("it puts line {n} in two places"))),
        }
        if lines[n - 1].fixed && !keep.contains(&n) {
            return Err(refused(format!("line {n} is the person's and has to stay")));
        }
    }
    if let Some(n) = all.iter().find(|n| **n > lines.len()) {
        return Err(refused(format!("there is no line {n}")));
    }
    if moved.len() > most {
        let message = format!("it moves {} lines, and {most} is the most", moved.len());
        return Err(refused(message));
    }
    let text_of = |n: usize| lines[n - 1].text.clone();
    let mut steps = Vec::new();
    for merge in each("merge") {
        let took: Vec<String> = numbers(&merge["lines"]).into_iter().map(text_of).collect();
        let gave = merged(merge["text"].as_str().unwrap_or_default(), &took)?;
        steps.push(Step {
            how: "merged",
            took,
            gave: Some(gave),
            by: None,
        });
    }
    for one in each("replaced") {
        let (line, by) = (number(&one["line"]), number(&one["by"]));
        if !keep.contains(&by) {
            return Err(refused(format!(
                "line {by}, which replaces {line}, does not stay"
            )));
        }
        let (old, new) = (text_of(line), text_of(by));
        if by < line || text::parts(&new).0 < text::parts(&old).0 {
            return Err(refused(format!("line {by} is no newer than {line}")));
        }
        steps.push(Step {
            how: "replaced",
            took: vec![old],
            gave: None,
            by: Some(new),
        });
    }
    steps.extend(moved.into_iter().map(|n| Step {
        how: "moved",
        took: vec![text_of(n)],
        gave: None,
        by: None,
    }));
    Ok(steps)
}

/// The one line that `took` become, with the newest of their dates.
fn merged(said: &str, took: &[String]) -> Result<String, Failure> {
    // In this order, as the first makes line breaks of what only looks like one.
    let said = crate::shared::text::untrusted::typeable(said);
    let said = crate::shared::text::one_line::one_line(&said);
    let said = text::parts(&said).1.to_owned();
    if js_trim(&said).is_empty() {
        return Err(refused("a merged line is empty".into()));
    }
    let sources = took.join("\n");
    let known: Vec<&str> = words(&sources).collect();
    // A number, a path or an address the agent made up would be believed from then on.
    let exact = |word: &&str| word.contains(|c: char| c.is_ascii_digit() || "/@".contains(c));
    if let Some(word) = words(&said)
        .filter(exact)
        .find(|word| !known.contains(word))
    {
        return Err(refused(format!(
            "\"{word}\" is in none of the lines it merges"
        )));
    }
    let newest = took.iter().filter_map(|line| text::parts(line).0).max();
    Ok(newest.map_or(said.clone(), |day| format!("{day}: {said}")))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    let edge = |c: char| !c.is_alphanumeric() && !"/@".contains(c);
    text.split_whitespace()
        .map(move |word| word.trim_matches(edge))
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Vec<Line> {
        let line = |text: &str| Line {
            text: text.to_owned(),
            fixed: text::parts(text).0.is_none(),
        };
        vec![
            line("2026-01-01: heights are in feet"),
            line("2026-01-02: the ferry leaves at 9"),
            line("2026-01-03: heights are in metres"),
            line("2026-01-04: the 9 ferry leaves from pier 2"),
            line("Ask me before a release"),
        ]
    }

    fn tidy(answer: Value) -> Result<Vec<Step>, String> {
        read(&answer.to_string(), &memory(), 1).map_err(|failure| failure.message)
    }

    #[test]
    fn a_reply_says_where_every_line_goes() {
        let steps = tidy(json!({"keep": [3, 5], "replaced": [{"line": 1, "by": 3}],
            "merge": [{"lines": [2, 4], "text": "The ferry leaves pier 2 at 9."}]}));
        let steps = steps.unwrap();
        assert_eq!(
            steps[0].gave.as_deref(),
            Some("2026-01-04: The ferry leaves pier 2 at 9.")
        );
        assert_eq!(
            steps[1].by.as_deref(),
            Some("2026-01-03: heights are in metres")
        );
    }

    #[test]
    fn a_merged_line_is_one_line() {
        let steps = tidy(json!({"keep": [1, 3, 5],
            "merge": [{"lines": [2, 4], "text": "The ferry leaves at 9\u{2028}from pier 2"}]}));
        assert_eq!(
            steps.unwrap()[0].gave.as_deref(),
            Some("2026-01-04: The ferry leaves at 9 from pier 2")
        );
    }

    #[test]
    fn a_reply_that_loses_or_makes_up_something_is_refused() {
        for (answer, why) in [
            (json!({"keep": [1, 2, 3, 5]}), "where line 4 went"),
            (json!({"keep": [1, 2, 3, 4, 5, 5]}), "line 5 in two places"),
            (json!({"keep": [1, 2, 3, 4, 5, 6]}), "no line 6"),
            (
                json!({"keep": [1, 2, 3, 4], "move": [5]}),
                "line 5 is the person's",
            ),
            (json!({"keep": [3, 4, 5], "move": [1, 2]}), "1 is the most"),
            (
                json!({"keep": [1, 2, 4, 5], "replaced": [{"line": 3, "by": 1}]}),
                "no newer",
            ),
            (
                json!({"keep": [2, 4, 5], "move": [3], "replaced": [{"line": 1, "by": 3}]}),
                "does not stay",
            ),
            (
                json!({"keep": [1, 3, 5], "merge": [{"lines": [2, 4], "text": "Ferry at 10, pier 2"}]}),
                "\"10\"",
            ),
            (
                json!({"keep": [1, 3, 5], "merge": [{"lines": [2, 4], "text": " "}]}),
                "refused",
            ),
            (json!({"keep": [1, 2, 3, 4, 5], "note": "hi"}), "refused"),
        ] {
            let said = tidy(answer.clone()).unwrap_err();
            assert!(said.contains(why), "{answer}: {said}");
        }
        assert!(read("I would keep them all.", &memory(), 1).is_err());
    }
}
