//! vault/mount/project-context.ts `projectContext`: a project's bounded overview (its hub, index
//! lines, notes, decisions and earlier goals, cut to 8000 bytes of JSON), and `mesa vault context`.

use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::notes::shelf::{ABOUT, Note, Shelf};
use crate::sessions::record::store::GENERAL_PROJECT;
use crate::vault::map::clip;

const CAP_INDEX: usize = 20;
const CAP_NOTES: usize = 20;
const CAP_DECISIONS: usize = 10;
const CAP_GOALS: usize = 10;
const CAP_ORG: usize = 10;
const CHARS_EXCERPT: usize = 2000;
const CHARS_HEADING: usize = 80;
const CHARS_LINE: usize = 200;
pub(crate) const CHARS_TITLE: usize = 100;
const HEADINGS: usize = 12;
/// The most bytes the overview's JSON takes.
pub const CONTEXT_BYTES: usize = 8000;
/// The order lists give up entries to the byte budget, the longest first.
const TRIM: [&str; 4] = ["notes", "index", "goals", "decisions"];
const CATEGORIES: [&str; 9] = [
    "raw", "wiki", "projects", "receipts", "daily", "index", "log", "agents", "user",
];

/// `HEADING` (`/^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$/`): its depth and text.
pub(super) fn heading(line: &str) -> Option<(usize, String)> {
    let rest = line.trim_start_matches(' ');
    if line.len() - rest.len() > 3 || line.contains(['\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    let after = rest.trim_start_matches('#');
    let depth = rest.len() - after.len();
    if !(1..=6).contains(&depth) {
        return None;
    }
    let ws = |c: char| c == ' ' || c == '\t';
    if after.is_empty() {
        return Some((depth, String::new()));
    }
    if !after.starts_with(ws) {
        return None;
    }
    let t = after.trim_start_matches(ws);
    // The shortest text whose remainder is `(?:[ \t]+#+)?[ \t]*`.
    let closes = |u: &str| {
        if u.chars().all(ws) {
            return true;
        }
        let v = u.trim_start_matches(ws);
        v.len() < u.len() && {
            let w = v.trim_start_matches('#');
            w.len() < v.len() && w.chars().all(ws)
        }
    };
    let cut = t
        .char_indices()
        .map(|(i, _)| i)
        .chain([t.len()])
        .find(|i| closes(&t[*i..]))?;
    Some((depth, t[..cut].to_owned()))
}

/// `headingsOf`: a body's headings, with any inside code left out: depth, text, and line trimmed.
fn headings_of(body: &str) -> Option<Vec<(usize, String, String)>> {
    let plain_text = crate::vault::reading::links::outside_code(body)?;
    let plain: Vec<&str> = plain_text.lines().collect();
    Some(
        body.lines()
            .enumerate()
            .filter_map(|(i, line)| {
                heading(plain.get(i).copied().unwrap_or_default())?;
                let (depth, text) = heading(line)?;
                Some((
                    depth,
                    text,
                    crate::shared::formats::schema::js_trim(line).to_owned(),
                ))
            })
            .collect(),
    )
}

/// `titleOf`: its frontmatter's `title`, else its first `# ` heading, else its file name.
pub(crate) fn title_of(path: &str, fields: &Value, body: &str) -> Option<String> {
    Some(clip(&full_title(path, fields, body)?, CHARS_TITLE))
}

pub(crate) fn full_title(path: &str, fields: &Value, body: &str) -> Option<String> {
    let title = fields
        .get("title")
        .and_then(Value::as_str)
        .map(crate::shared::formats::schema::js_trim);
    let first = headings_of(body)?
        .into_iter()
        .find(|h| h.0 == 1 && !h.1.is_empty())
        .map(|h| h.1);
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.strip_suffix(".md").unwrap_or(name);
    let chosen = title
        .filter(|t| !t.is_empty())
        .map(String::from)
        .or(first)
        .unwrap_or_else(|| name.to_owned());
    Some(chosen)
}

/// A note as the reader reads it: its frontmatter and body; `None` for one this port leaves.
fn read_item(vault: &str, path: &str) -> Option<(Value, String)> {
    let bytes = std::fs::read(Path::new(vault).join(path)).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let (fields, body) = crate::vault::reading::note::note(&text)?;
    Some((fields, body.to_owned()))
}

/// What the overview left out.
#[derive(Default, Clone)]
struct Left {
    lists: HashMap<&'static str, usize>,
    hub: bool,
}

/// `hintOf`: what the overview left out, then the commands that read the rest.
fn hint_of(project: &str, left: &Left, empty: bool, vault: bool) -> String {
    if !vault {
        return "The vault does not exist yet: mesa vault init lays it out.".into();
    }
    let general = project == GENERAL_PROJECT;
    if empty {
        return if general {
            "No notes in the vault yet, and no earlier General sessions.".into()
        } else {
            format!(
                "Nothing in the vault for {project} yet: no hub at projects/{project}.md, no notes, and no earlier sessions."
            )
        };
    }
    let mut parts = Vec::new();
    if left.hub {
        parts.push("the rest of the hub".to_owned());
    }
    for (list, noun) in [
        ("index", "index line"),
        ("notes", "note"),
        ("decisions", "decision"),
        ("goals", "goal"),
    ] {
        let n = left.lists.get(list).copied().unwrap_or(0);
        if n > 0 {
            parts.push(crate::impact::report::counted(n, noun));
        }
    }
    let said = match parts.len() {
        0 => None,
        1 => Some(parts[0].clone()),
        n => Some(format!(
            "{} and {}",
            parts[..n - 1].join(", "),
            parts[n - 1]
        )),
    };
    let (list, goals) = if general {
        (
            "mesa vault list".to_owned(),
            "mesa vault goals --general".to_owned(),
        )
    } else {
        (
            format!("mesa vault list --project {project}"),
            format!("mesa vault goals {project}"),
        )
    };
    let said = said.map_or("Nothing left out.".to_owned(), |s| {
        format!("Left out: {s}.")
    });
    format!(
        "{said} mesa vault read <path> reads a note in full, {list} lists every item, and {goals} lists earlier goals."
    )
}

/// The company's notes that name `project`, then those that name none, each the newest first.
fn org_rows(shelf: &Shelf, project: &str) -> Vec<Value> {
    let general = project == GENERAL_PROJECT;
    let mut notes: Vec<&Note> = shelf.of_project((!general).then_some(project)).collect();
    let key = |note: &Note, key: &str| note.item.get(key).cloned().unwrap_or_default();
    notes.sort_by_key(|n| std::cmp::Reverse(key(n, "modified").as_str().map(str::to_owned)));
    notes.sort_by_key(|n| !general && key(n, "project") != project);
    let row = |note: &&Note| {
        let (fields, body) = crate::vault::reading::note::parse_note(&note.text)?;
        let title = title_of(&note.path, &fields, body)?;
        Some(
            json!({"path": note.item["path"], "title": crate::shared::text::untrusted::clean(&title)}),
        )
    };
    notes.iter().filter_map(row).collect()
}

/// `projectContext(deps, project, {exclude})` of a registered project or General, with a list of its own for
/// the notes of the company, when there is one.
pub fn project_context(
    dir: &Path,
    vault: &str,
    project: &str,
    exclude: Option<&str>,
    shelf: Option<&Shelf>,
) -> Option<Result<Value, Failure>> {
    let exists = std::fs::metadata(vault);
    let items = match &exists {
        Err(_) => Vec::new(),
        Ok(meta) if !meta.is_dir() => {
            return Some(Err(Failure::new(
                "invalid_config",
                format!("vault {vault} is not a folder"),
            )));
        }
        Ok(_) => crate::vault::reading::list::inventory(vault)?,
    };
    from_items(dir, vault, project, exclude, shelf, &items)
}

/// Scoped recall uses one inventory for the overview and the search.
pub(crate) fn from_items(
    dir: &Path,
    vault: &str,
    project: &str,
    exclude: Option<&str>,
    shelf: Option<&Shelf>,
    items: &[Map<String, Value>],
) -> Option<Result<Value, Failure>> {
    let general = project == GENERAL_PROJECT;
    let exists = Path::new(vault).exists();
    let field =
        |i: &Map<String, Value>, k: &str| i.get(k).and_then(Value::as_str).map(String::from);
    let by_path: HashMap<String, &Map<String, Value>> = items
        .iter()
        .map(|i| (field(i, "path").unwrap_or_default(), i))
        .collect();

    let hub_path = format!("projects/{project}.md");
    let hub_note = if general || !by_path.contains_key(&hub_path) {
        None
    } else {
        read_item(vault, &hub_path)
    };
    let mut hub = match &hub_note {
        Some((_, body)) => Some((
            hub_path.clone(),
            headings_of(body)?
                .into_iter()
                .take(HEADINGS)
                .map(|h| clip(&h.2, CHARS_HEADING))
                .collect::<Vec<_>>(),
            clip(crate::shared::formats::schema::js_trim(body), CHARS_EXCERPT),
        )),
        None => None,
    };

    let mut index = Vec::new();
    if by_path.contains_key("index.md")
        && let Some((_, body)) = read_item(vault, "index.md")
    {
        let paths: Vec<&str> = items
            .iter()
            .filter_map(|i| i.get("path")?.as_str())
            .collect();
        let links = crate::vault::reading::links::resolve_links(
            &crate::vault::reading::links::index(&paths),
            "index.md",
            &body,
        )?;
        let leads = |l: &crate::vault::reading::links::Link| match &l.resolution {
            crate::vault::reading::links::Resolution::Resolved(p) => {
                by_path.get(p).is_some_and(|i| {
                    !crate::vault::tidy::archived(p)
                        && !i.contains_key("supersededBy")
                        && (general || field(i, "project").as_deref() == Some(project))
                })
            }
            _ => general,
        };
        // linkedLines: the lines holding a link that leads, the last one first: Mesa adds a new note's at the end.
        let (mut next, mut at) = (0, 0);
        for line in body.split('\n') {
            let end = at + line.len();
            let mut named = false;
            while next < links.len() && links[next].start < end {
                named = named || leads(&links[next]);
                next += 1;
            }
            if named {
                index.push(clip(
                    crate::shared::formats::schema::js_trim(line),
                    CHARS_LINE,
                ));
            }
            at = end + 1;
        }
        index.reverse();
    }

    let not_notes = ["receipts", "index", "log", "agents"];
    let mut own: Vec<&Map<String, Value>> = items
        .iter()
        .filter(|i| {
            i["kind"] == "markdown"
                && !i.contains_key("supersededBy")
                && !field(i, "path").is_some_and(|p| crate::vault::tidy::archived(&p))
                && !not_notes.contains(&i["category"].as_str().unwrap_or_default())
        })
        .filter(|i| {
            general
                || (field(i, "project").as_deref() == Some(project)
                    && field(i, "path").as_deref() != Some(hub_path.as_str()))
        })
        .collect();
    // `modified.localeCompare` throws on an item without one.
    for i in &own {
        field(i, "modified")?;
    }
    own.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(
            &field(b, "modified").unwrap_or_default(),
            &field(a, "modified").unwrap_or_default(),
        )
        .then_with(|| {
            crate::shared::text::collate::js_cmp(
                &field(a, "path").unwrap_or_default(),
                &field(b, "path").unwrap_or_default(),
            )
        })
    });
    let own: Vec<(&Map<String, Value>, Value, String)> = own
        .into_iter()
        .filter_map(|i| read_item(vault, i["path"].as_str()?).map(|(f, b)| (i, f, b)))
        .collect();
    let is_decision = |f: &Value| f.get("type") == Some(&json!("decision"));
    let notes: Vec<_> = own.iter().filter(|(_, f, _)| !is_decision(f)).collect();
    let mut decisions: Vec<_> = own
        .iter()
        .filter(|(_, f, _)| is_decision(f))
        .map(|d| {
            let path = d.0["path"].as_str().unwrap_or_default();
            let name = path.rsplit('/').next().unwrap_or(path);
            let b = name.as_bytes();
            let day = (b.len() > 10
                && b[..10].iter().enumerate().all(|(i, c)| {
                    if i == 4 || i == 7 {
                        *c == b'-'
                    } else {
                        c.is_ascii_digit()
                    }
                })
                && b[10] == b'-')
                .then(|| name[..10].to_owned());
            let modified = field(d.0, "modified").unwrap_or_default();
            (
                d,
                day.unwrap_or_else(|| modified.chars().take(10).collect()),
            )
        })
        .collect();
    decisions.sort_by(|a, b| crate::shared::text::collate::locale_cmp(&b.1, &a.1));

    let goals =
        match crate::vault::reading::session_goals::goals(dir, vault, project, usize::MAX, exclude)
        {
            Ok(goals) => goals,
            Err(failure) => return Some(Err(failure)),
        };
    let mut left = Left::default();
    left.lists
        .insert("index", index.len().saturating_sub(CAP_INDEX));
    left.lists
        .insert("notes", notes.len().saturating_sub(CAP_NOTES));
    left.lists
        .insert("decisions", decisions.len().saturating_sub(CAP_DECISIONS));
    left.lists
        .insert("goals", goals.len().saturating_sub(CAP_GOALS));
    left.hub = hub_note.as_ref().is_some_and(|(_, body)| {
        hub.as_ref()
            .is_some_and(|h| h.2 != crate::shared::formats::schema::js_trim(body))
    });
    let empty = hub.is_none() && index.is_empty() && own.is_empty() && goals.is_empty();

    let mut lists: HashMap<&str, Vec<Value>> = HashMap::new();
    lists.insert(
        "index",
        index.into_iter().take(CAP_INDEX).map(Value::from).collect(),
    );
    let mut rows = Vec::new();
    for (i, f, b) in notes.into_iter().take(CAP_NOTES) {
        let path = i["path"].as_str()?;
        rows.push(json!({"path": path, "title": title_of(path, f, b)?, "modified": i["modified"]}));
    }
    lists.insert("notes", rows);
    let mut rows = Vec::new();
    for ((i, f, b), when) in decisions.into_iter().take(CAP_DECISIONS) {
        let path = i["path"].as_str()?;
        rows.push(json!({"title": title_of(path, f, b)?, "path": path, "when": when}));
    }
    lists.insert("decisions", rows);
    lists.insert("goals", goals.into_iter().take(CAP_GOALS).collect());
    let org = shelf.map_or(Vec::new(), |shelf| org_rows(shelf, project));
    left.lists.insert("org", org.len().saturating_sub(CAP_ORG));
    lists.insert("org", org.into_iter().take(CAP_ORG).collect());
    let counts = general.then(|| {
        let mut counts = Map::new();
        for c in CATEGORIES {
            counts.insert(
                c.into(),
                json!(items.iter().filter(|i| i["category"] == c).count()),
            );
        }
        Value::Object(counts)
    });
    let build = |lists: &HashMap<&str, Vec<Value>>,
                 hub: &Option<(String, Vec<String>, String)>,
                 left: &Left| {
        let mut c = Map::new();
        c.insert("project".into(), json!(project));
        c.insert(
            "hub".into(),
            hub.as_ref().map_or(
                Value::Null,
                |(p, h, e)| json!({"path": p, "headings": h, "excerpt": e}),
            ),
        );
        if let Some(counts) = &counts {
            c.insert("counts".into(), counts.clone());
        }
        for k in ["index", "notes", "decisions", "goals"] {
            c.insert(k.into(), Value::Array(lists[k].clone()));
        }
        let mut more = hint_of(project, left, empty, exists);
        if let Some(shelf) = shelf {
            c.insert("org".into(), Value::Array(lists["org"].clone()));
            c.insert("company".into(), json!(shelf.company));
            if !lists["org"].is_empty() || left.lists["org"] > 0 {
                // Also said where the person has nothing of their own for the project.
                let left = match left.lists["org"] {
                    0 => String::new(),
                    n => format!(
                        ", and mesa vault search finds the {} left out",
                        crate::impact::report::counted(n, "company note")
                    ),
                };
                more = format!(
                    "{more} mesa vault read org:<path> reads a company note{left}. {ABOUT}"
                );
            }
            if let Some(why) = &shelf.problem {
                more = format!("{more} {}.", clip(why, CHARS_LINE));
            }
        }
        c.insert("more".into(), json!(more));
        Value::Object(c)
    };
    // fit: the longest list gives up its last entry first, then the hub's excerpt shortens.
    loop {
        let context = build(&lists, &hub, &left);
        let size = crate::shared::formats::js_json::compact(&context).len();
        if size <= CONTEXT_BYTES {
            return Some(Ok(context));
        }
        // The company's notes go before anything of the person's own.
        if lists.get_mut("org")?.pop().is_some() {
            *left.lists.get_mut("org")? += 1;
            continue;
        }
        let over = size - CONTEXT_BYTES;
        let longest = TRIM.iter().copied().reduce(|a, b| {
            if lists[b].len() > lists[a].len() {
                b
            } else {
                a
            }
        })?;
        if !lists[longest].is_empty() {
            lists.get_mut(longest)?.pop();
            *left.lists.get_mut(longest)? += 1;
        } else if let Some(h) = hub.as_mut().filter(|h| h.2.encode_utf16().count() > 3) {
            let chars = h.2.chars().count();
            h.2 = clip(&h.2, 3usize.max(chars.saturating_sub(over + 3)));
            left.hub = true;
        } else {
            return Some(Ok(context));
        }
    }
}

/// `mesa vault context [project] [--general]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let exclude = match crate::vault::reading::session_goals::caller_id(call) {
        Ok(id) => id,
        Err(code) => return Some(code),
    };
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let project = match crate::vault::reading::session_goals::project_of(call) {
        Ok(p) => p,
        Err(code) => return Some(code),
    };
    let dir = crate::profile::context::path_of(call, "sessions");
    let context = match project_context(
        Path::new(&dir),
        // ConfigSchema requires the vault.
        config["vault"].as_str().unwrap_or_default(),
        &project,
        exclude.as_deref(),
        Shelf::here(call).as_ref(),
    )? {
        Ok(context) => context,
        Err(failure) => return Some(failure.answer(json)),
    };
    Some(crate::cli::output::say_data(
        json,
        &context,
        &context_text(&context),
    ))
}

/// The CLI's `contextText`.
fn context_text(c: &Value) -> String {
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let project = c["project"].as_str().unwrap_or_default();
    let mut lines = vec![if project == GENERAL_PROJECT {
        "General".to_owned()
    } else {
        project.to_owned()
    }];
    match c["hub"].as_object() {
        Some(hub) => lines.extend([
            format!("hub: {}", hub["path"].as_str().unwrap_or_default()),
            String::new(),
            hub["excerpt"].as_str().unwrap_or_default().to_owned(),
            String::new(),
        ]),
        None => lines.push("hub: none".into()),
    }
    if let Some(counts) = c.get("counts").and_then(Value::as_object) {
        let said: Vec<String> = counts.iter().map(|(k, n)| format!("{k} {n}")).collect();
        lines.push(format!("items: {}", said.join(", ")));
    }
    let section = |lines: &mut Vec<String>, title: &str, rows: Vec<Vec<String>>| {
        if rows.is_empty() {
            lines.push(format!("{title}: none"));
            return;
        }
        lines.push(format!("{title}:"));
        let rows: Vec<Vec<&str>> = rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        lines.extend(
            crate::cli::columns::columns(&rows)
                .into_iter()
                .map(|l| format!("  {l}")),
        );
    };
    let list = |k: &str| c[k].as_array().cloned().unwrap_or_default();
    section(
        &mut lines,
        "index",
        list("index")
            .iter()
            .map(|l| vec![l.as_str().unwrap_or_default().to_owned()])
            .collect(),
    );
    section(
        &mut lines,
        "notes",
        list("notes")
            .iter()
            .map(|n| vec![text(n, "modified"), text(n, "path"), text(n, "title")])
            .collect(),
    );
    section(
        &mut lines,
        "decisions",
        list("decisions")
            .iter()
            .map(|d| vec![text(d, "when"), text(d, "path"), text(d, "title")])
            .collect(),
    );
    section(
        &mut lines,
        "goals",
        list("goals")
            .iter()
            .map(crate::vault::reading::session_goals::goal_row)
            .collect(),
    );
    if let Some(company) = c["company"].as_str() {
        let rows = list("org");
        let rows = rows.iter().map(|n| vec![text(n, "path"), text(n, "title")]);
        section(&mut lines, &format!("from {company}"), rows.collect());
    }
    lines.push(text(c, "more"));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::heading;

    #[test]
    fn reads_headings_as_the_pattern_does() {
        assert_eq!(heading("## Purpose ##"), Some((2, "Purpose".into())));
        assert_eq!(heading("#"), Some((1, String::new())));
        assert_eq!(heading("#x"), None);
        assert_eq!(heading("####### x"), None);
        assert_eq!(heading("    # x"), None);
        assert_eq!(heading("# a # b"), Some((1, "a # b".into())));
        assert_eq!(heading("# #"), Some((1, "#".into())));
    }
}
