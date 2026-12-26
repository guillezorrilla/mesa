//! The questions of one prompt that asks several, or takes several choices of one: how they show,
//! and what a person's words on the command line answer (`mesa answer --question`, `--answers`).

use serde_json::{Map, Value, json};

use crate::agents::reading::prompt_readers::Asked;
use crate::cli::dispatch::Call;

/// What a person gives one question: its choices by place, a typed answer, or both.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub options: Vec<usize>,
    pub text: Option<String>,
}

/// The answers one command gives, each with its question's place, in order.
pub type Replies = Vec<(usize, Reply)>;

/// The prompt in one line: its first question, and how many more it asks.
pub fn summary(questions: &[Asked]) -> String {
    let first = questions.first().map_or("", |q| q.text.as_str());
    match questions.len() {
        0 | 1 => first.to_owned(),
        2 => format!("{first} (and 1 more question)"),
        n => format!("{first} (and {} more questions)", n - 1),
    }
}

/// The prompt's `questions`, as `mesa prompt --json` and the cards read them.
pub fn shown(questions: &[Asked]) -> Value {
    questions
        .iter()
        .map(|q| json!({"question": q.text, "multi": q.multi, "options": q.choices}))
        .collect()
}

/// `shown` as the CLI's lines.
pub fn listed(questions: &[Value]) -> Vec<String> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut lines = Vec::new();
    for (at, q) in questions.iter().enumerate() {
        let many = if q["multi"] == true {
            " (one or more)"
        } else {
            ""
        };
        lines.push(format!(
            "question {}: {}{many}",
            at + 1,
            text(&q["question"])
        ));
        for o in q["options"].as_array().into_iter().flatten() {
            lines.push(format!("  {}: {}", text(&o["id"]), text(&o["label"])));
        }
    }
    lines.push("  or a typed answer to any: --text \"...\"".into());
    lines
}

/// What the command line answers of `questions`: all of them (`--answers`), or the one
/// `--question` names, which a prompt of one question need not.
pub fn replies(
    call: &Call,
    questions: &[Asked],
    option: Option<&str>,
    text: Option<&str>,
) -> Result<Replies, String> {
    let count = questions.len();
    let named = call.values.value("question");
    if let Some(all) = call.values.value("answers") {
        if named.is_some() || option.is_some() || text.is_some() {
            return Err("--answers gives every answer; leave out the others".into());
        }
        return all_of(questions, all);
    }
    let at = match named {
        None if count == 1 => 0,
        None => {
            return Err(format!(
                "this prompt asks {count} questions; name one with --question 1 to {count}, or give every answer with --answers"
            ));
        }
        Some(n) => match n.parse::<usize>() {
            Ok(n) if (1..=count).contains(&n) => n - 1,
            _ => return Err(format!("--question must be 1 to {count}")),
        },
    };
    Ok(vec![(at, reply(at, &questions[at], option, text)?)])
}

/// `--answers`: a JSON list with one `{"option": "1,3", "text": "..."}` for each question.
fn all_of(questions: &[Asked], given: &str) -> Result<Replies, String> {
    let given: Vec<Map<String, Value>> = serde_json::from_str(given).map_err(
        |_| r#"--answers must be a JSON list such as [{"option":"1,3"},{"text":"..."}]"#,
    )?;
    if given.len() != questions.len() {
        return Err(format!(
            "--answers must have one answer for each of the {} questions",
            questions.len()
        ));
    }
    let one = |(at, (q, one)): (usize, (&Asked, &Map<String, Value>))| {
        let word = |k: &str| match one.get(k) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.as_str())),
            Some(_) => Err(format!("--answers: question {}'s {k} must be text", at + 1)),
        };
        Ok((at, reply(at, q, word("option")?, word("text")?)?))
    };
    questions.iter().zip(&given).enumerate().map(one).collect()
}

fn reply(at: usize, q: &Asked, option: Option<&str>, text: Option<&str>) -> Result<Reply, String> {
    let n = at + 1;
    let mut options = Vec::new();
    for id in option.unwrap_or_default().split(',').map(str::trim) {
        if id.is_empty() {
            continue;
        }
        let Some(found) = q.choices.iter().position(|c| c["id"] == id) else {
            let ids: Vec<&str> = q.choices.iter().filter_map(|c| c["id"].as_str()).collect();
            return Err(format!(
                "no option {id} on question {n}; choose from: {}",
                ids.join(", ")
            ));
        };
        if !options.contains(&found) {
            options.push(found);
        }
    }
    options.sort_unstable();
    // One line: a newline would leave the dialog's field.
    let text = text
        .map(|t| crate::shared::text::untrusted::typeable(t).replace(['\n', '\t'], " "))
        .map(|t| crate::shared::formats::schema::js_trim(&t).to_owned())
        .filter(|t| !t.is_empty());
    match options.len() + usize::from(text.is_some()) {
        0 => Err(format!(
            "question {n} has no answer; pass an option or --text"
        )),
        1 => Ok(Reply { options, text }),
        _ if q.multi => Ok(Reply { options, text }),
        _ => Err(format!("question {n} takes one answer")),
    }
}

/// A reply as a person reads it, and as Claude Code is told it: its labels and its words.
pub fn said(q: &Asked, reply: &Reply) -> String {
    let labels = reply
        .options
        .iter()
        .filter_map(|o| q.choices[*o]["label"].as_str());
    labels
        .chain(reply.text.as_deref())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every reply with its question, as the receipt and the command say it.
pub fn all_said(questions: &[Asked], replies: &Replies) -> String {
    let lines = replies
        .iter()
        .map(|(at, r)| format!("{}: {}", questions[*at].text, said(&questions[*at], r)));
    lines.collect::<Vec<_>>().join("\n")
}

/// The replies as a receipt's inputs keep them; `short` cuts and redacts what was typed.
pub fn kept(replies: &Replies, short: impl Fn(&str) -> String) -> Value {
    let one = |(at, r): &(usize, Reply)| {
        let mut one = json!({"question": at + 1});
        if !r.options.is_empty() {
            let ids: Vec<String> = r.options.iter().map(|o| (o + 1).to_string()).collect();
            one["option"] = json!(ids.join(","));
        }
        if let Some(text) = &r.text {
            one["text"] = json!(short(text));
        }
        one
    };
    replies.iter().map(one).collect()
}
