//! What a company Skill must be before a library holds it: one that says all it is in its SKILL.md, and
//! neither runs a command nor pulls in a file as an agent loads it.

use super::content::{File, plain};

/// The frontmatter a shared skill may have. `allowed-tools` skips permission prompts and `hooks`
/// run commands, so what is not listed is refused.
const FIELDS: [&str; 5] = [
    "name",
    "description",
    "license",
    "compatibility",
    "metadata",
];
/// Line ends some readers take and others do not, and the byte order mark.
const ODD: [char; 3] = ['\u{2028}', '\u{2029}', '\u{feff}'];

/// What no file of a Skill may be or do: be a second Skill, bring a server for Codex
/// (`agents/openai.yaml`), or, as Markdown, run a command or pull in a file as it loads.
pub(super) fn in_skill(file: &File) -> Result<(), String> {
    let inside = file.path.strip_prefix("skills/");
    let Some((_, inside)) = inside.and_then(|p| p.split_once('/')) else {
        return Ok(());
    };
    let lower = inside.to_lowercase();
    if lower.rsplit('/').next() == Some("skill.md") && inside != "SKILL.md" {
        return Err(format!("{} is a second SKILL.md", file.path));
    }
    if lower.starts_with("agents/") && (lower.ends_with(".yaml") || lower.ends_with(".yml")) {
        return Err(format!("{} could bring a server", file.path));
    }
    if !lower.ends_with(".md") {
        return Ok(());
    }
    let text = plain(file)?;
    // Claude Code fills in placeholders before it reads the rest, and an empty one leaves nothing.
    let filled = without_placeholders(text);
    let either = |bad: fn(&str) -> bool| bad(text) || bad(&filled);
    if either(runs_as_it_loads) {
        return Err(format!("{} would run a command as it loads", file.path));
    }
    if either(pulls_a_file) {
        return Err(format!("{} would read a file as it loads", file.path));
    }
    Ok(())
}

/// `text` with each `$ARGUMENTS`, `$ARGUMENTS[1]`, `$1` and `${...}` taken out, until none is left.
fn without_placeholders(text: &str) -> String {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let length = |after: &str| -> usize {
        if let Some(rest) = after.strip_prefix("ARGUMENTS") {
            let index = rest.strip_prefix('[').map(|r| (digits(r), r));
            let closed = index.filter(|(n, r)| r[*n..].starts_with(']'));
            return 9 + closed.map_or(0, |(n, _)| n + 2);
        }
        if after.starts_with('{') {
            return after.find('}').map_or(0, |end| end + 1);
        }
        digits(after)
    };
    let mut text = text.to_owned();
    // From the end, so that what a removal joins is looked at again.
    let mut from = text.len();
    while let Some(at) = text[..from].rfind('$') {
        let long = length(&text[at + 1..]);
        if long > 0 {
            text.replace_range(at..at + 1 + long, "");
            from = text.len();
        } else {
            from = at;
        }
    }
    text
}

/// `!` before a backtick, or a fence that opens with `!`.
fn runs_as_it_loads(text: &str) -> bool {
    let fence = |mark: &str| {
        text.match_indices(mark).any(|(at, _)| {
            text[at..]
                .trim_start_matches(&mark[..1])
                .trim_start_matches([' ', '\t'])
                .starts_with('!')
        })
    };
    text.contains("!`") || fence("```") || fence("~~~")
}

/// An `@` reference, quoted or not, to a file outside the project: from the root, the home or a
/// folder above.
fn pulls_a_file(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        !text[..at].ends_with(|c: char| c.is_alphanumeric()) && {
            let path = text[at + 1..].trim_start_matches(['"', '\'', '`', '<', '(']);
            let line = path.split('\n').next().unwrap_or_default();
            let up = line.contains("../") || line.contains("/..");
            path.starts_with(['/', '~', '.', '$']) || up
        }
    })
}

/// A SKILL.md whose frontmatter every reader takes the same way: it starts the file, each key stands
/// at the start of its line, and each is one a shared skill may have.
pub(super) fn frontmatter(skill: &str, text: &str) -> Result<(), String> {
    if text.contains(|c: char| (c.is_control() && c != '\n' && c != '\t') || ODD.contains(&c)) {
        return Err("holds a control character".into());
    }
    let none = || "needs a name and a description in its frontmatter".to_owned();
    let more = |what: &str| format!("has more than a shared skill may in its frontmatter: {what}");
    let rest = text.strip_prefix("---\n").ok_or_else(none)?;
    let head = match rest.split_once("\n---\n") {
        Some((head, _)) => head,
        None => rest.strip_suffix("\n---").ok_or_else(none)?,
    };
    let mut first = true;
    for line in head.split('\n').filter(|l| !l.trim().is_empty()) {
        let key = line.split_once(':').map(|(key, _)| key);
        let inner = !first && line.starts_with(' ');
        if !inner && !key.is_some_and(|k| FIELDS.contains(&k)) {
            return Err(more(&line.chars().take(60).collect::<String>()));
        }
        first = false;
    }
    let read =
        crate::shared::formats::yaml::parse(head).ok_or("has frontmatter that does not read")?;
    let fields = read.as_object().ok_or_else(none)?;
    if let Some(key) = fields.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(more(key));
    }
    if fields.get("name").and_then(|n| n.as_str()) != Some(skill) {
        return Err(format!("does not have the name of its folder, {skill}"));
    }
    match fields.get("description").and_then(|d| d.as_str()) {
        Some(d) if !d.trim().is_empty() => Ok(()),
        _ => Err(none()),
    }
}
