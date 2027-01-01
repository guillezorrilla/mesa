//! vault/search.ts `searchVault` and `mesa vault search`: the vault's items with every word of
//! the query in them, case aside, or half the content words (2 at least) of a longer one, ranked, each
//! with up to 3 snippets. History and superseded decisions are left out unless asked for.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::library::notes::content::PREFIX;
use crate::library::notes::shelf::{ABOUT, Note, Shelf};

const DEFAULT_LIMIT: usize = 10;
/// The limit of a search of everything.
const ALL_LIMIT: usize = 50;
const SNIPPETS: usize = 3;
const SNIPPET_LENGTH: usize = 200;
/// How much of a long line a snippet keeps before the word it found.
const LEAD: usize = 40;
const PARTIAL_WORDS: usize = 3;
const PARTIAL_HELD: usize = 2;

/// lib/shared-words.ts: common words of four letters or more.
const STOPWORDS: &str = "about above after again also always another back been before being below between both cannot could does doing done down during each either else even ever every from further have having here into just keep know like make many more most much must need never only other over please same should since some still such than that their them then there these they thing things this those through under until upon very want were what when where whether which while will with within without would your yours";

fn word(c: char) -> bool {
    use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
    let g = icu_properties::CodePointMapData::<GeneralCategory>::new().get(c);
    GeneralCategoryGroup::Letter.contains(g) || GeneralCategoryGroup::Number.contains(g)
}

/// `contentWords`: lowercased runs of letters and digits, 4 or more long, no stopword, once each
/// in their order.
pub fn content_words(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut words: Vec<String> = Vec::new();
    let mut run = String::new();
    let mut push = |run: &mut String| {
        if run.chars().count() >= 4
            && !STOPWORDS.split(' ').any(|s| s == run)
            && !words.contains(run)
        {
            words.push(run.clone());
        }
        run.clear();
    };
    for c in lower.chars() {
        if word(c) {
            run.push(c);
        } else {
            push(&mut run);
        }
    }
    push(&mut run);
    words
}

/// What search reads of an item beside its path: where its words count, and where lines show.
fn searched(vault: &str, item: &Map<String, Value>) -> (String, Vec<String>) {
    let kind = item["kind"].as_str().unwrap_or_default();
    if !["markdown", "canvas", "base"].contains(&kind) {
        return (String::new(), Vec::new());
    }
    let path = item["path"].as_str().unwrap_or_default();
    let Ok(bytes) = std::fs::read(std::path::Path::new(vault).join(path)) else {
        return (String::new(), Vec::new());
    };
    words_in(kind, String::from_utf8_lossy(&bytes).into_owned())
}

/// The same of a text that is read already.
fn words_in(kind: &str, text: String) -> (String, Vec<String>) {
    let lines = |t: &str| t.split('\n').map(String::from).collect::<Vec<_>>();
    match kind {
        "base" => (text.clone(), lines(&text)),
        "canvas" => {
            let texts = canvas_texts(&text).join("\n");
            let shown = if texts.is_empty() {
                Vec::new()
            } else {
                lines(&texts)
            };
            (texts, shown)
        }
        _ => {
            // Frontmatter that does not read as a mapping counts as body text.
            let (fields, body) = match crate::vault::reading::note::note(&text) {
                Some((frontmatter, body)) => (frontmatter.as_object().cloned(), body),
                None => (None, text.as_str()),
            };
            let mut parts: Vec<String> =
                crate::shared::formats::js_json::object_order(fields.unwrap_or_default())
                    .values()
                    .map(|v| {
                        v.as_str().map_or_else(
                            || crate::shared::formats::js_json::compact(v),
                            String::from,
                        )
                    })
                    .collect();
            parts.push(body.to_owned());
            (parts.join("\n"), lines(&text))
        }
    }
}

/// reader.ts `canvasOf`'s text nodes' text; none for a file that is no JSON Canvas.
/// shortcut: serde_json refuses numbers past f64 (1e400) and lone surrogates JSON.parse takes, so
/// such a canvas reads as none here; upgrade to a JS-exact parser if a canvas ever holds them.
pub fn canvas_texts(text: &str) -> Vec<String> {
    let canvas: Value = if crate::shared::formats::schema::js_trim(text).is_empty() {
        json!({})
    } else {
        match serde_json::from_str(text) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        }
    };
    canvas
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|n| n.get("type") == Some(&json!("text")))
        .filter_map(|n| n.get("text")?.as_str().map(String::from))
        .collect()
}

/// Byte offsets in the original line. Lowercasing can change a character's length.
fn matches<'a>(line: &'a str, words: &'a [String]) -> impl Iterator<Item = usize> + 'a {
    let lower = line.to_lowercase();
    let mut offset = 0;
    line.char_indices().filter_map(move |(at, c)| {
        let rest = lower.get(offset..)?;
        offset += c.to_lowercase().map(char::len_utf8).sum::<usize>();
        words
            .iter()
            .any(|word| rest.starts_with(word))
            .then_some(at)
    })
}

fn lead(line: &str, at: usize) -> usize {
    line[..at]
        .char_indices()
        .rev()
        .nth(LEAD - 1)
        .map_or(0, |(i, _)| i)
}

/// The displayed snippet and the unbroken words within it. A clipped
/// "releases..." must never contribute "release" to automatic advice.
pub(crate) fn snippet(line: &str, start: usize, limit: usize) -> (String, &str, bool) {
    let dots = if start > 0 { "..." } else { "" };
    let tail = &line[start..];
    let room = limit - dots.len();
    let mut visible = tail;
    let complete = tail.char_indices().nth(room).is_none();
    if !complete {
        let end = tail.char_indices().nth(room - 3).unwrap().0;
        visible = &tail[..end];
        if tail[end..].starts_with(word) {
            visible = visible.trim_end_matches(word);
        }
    }
    if line[..start].ends_with(word) {
        visible = visible.trim_start_matches(word);
    }
    let text: String = dots.chars().chain(tail.chars()).take(limit + 1).collect();
    (crate::vault::map::clip(&text, limit), visible, complete)
}

pub(crate) struct Passage {
    pub line: usize,
    pub text: String,
    pub shared: Vec<String>,
}

/// Prefer distinct words across title and passage, then in the passage itself.
/// Drop the lead-in only to fit another match. Losing "do not" can reverse a rule.
pub(crate) fn passage(body: &str, title: &str, words: &[String]) -> Option<Passage> {
    passage_where(body, title, words, |_| true)
}

pub(crate) fn passage_where(
    body: &str,
    title: &str,
    words: &[String],
    accept: impl Fn(&[String]) -> bool,
) -> Option<Passage> {
    let title = content_words(title);
    let wanted: std::collections::HashSet<_> = words.iter().map(String::as_str).collect();
    let mut best = None;
    let mut score = None;
    for (index, raw) in body.lines().enumerate() {
        let line = crate::shared::formats::schema::js_trim(raw);
        if line.is_empty() || super::project_context::heading(raw).is_some() {
            continue;
        }
        // The opening line is also the fallback for a title-only hit.
        let opening = best.is_none().then_some((0, true));
        let long = line.char_indices().nth(SNIPPET_LENGTH).is_some();
        let mut offset = 0;
        let windows = line
            .split_inclusive(|c| !word(c))
            .filter_map(|part| {
                let at = offset;
                offset += part.len();
                let token = part.trim_end_matches(|c| !word(c));
                (!token.is_empty() && wanted.contains(token.to_lowercase().as_str())).then_some(at)
            })
            .flat_map(|at| [(lead(line, at), true), (at, false)]);
        for (start, with_lead) in opening.into_iter().chain(windows) {
            let start = if long { start } else { 0 };
            let (text, whole, complete) = snippet(line, start, SNIPPET_LENGTH);
            let held = content_words(whole);
            let shared: Vec<_> = words
                .iter()
                .filter(|w| title.contains(w) || held.contains(w))
                .cloned()
                .collect();
            let count = shared.iter().filter(|w| held.contains(w)).count();
            let rank = (shared.len(), count, with_lead, count > 0 && complete);
            if score.is_none_or(|top| rank > top) && accept(&shared) {
                best = Some(Passage {
                    line: index + 1,
                    text,
                    shared,
                });
                score = Some(rank);
                if count == words.len() && with_lead && complete {
                    return best;
                }
            }
            if !long {
                break;
            }
        }
    }
    best
}

fn matches_in(lines: &[String], words: &[String]) -> Vec<Value> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, raw)| {
            let line = crate::shared::formats::schema::js_trim(raw);
            let at = matches(line, words).next()?;
            let start = if line.chars().count() <= SNIPPET_LENGTH {
                0
            } else {
                lead(line, at)
            };
            Some(json!({"line": index + 1, "text": snippet(line, start, SNIPPET_LENGTH).0}))
        })
        .take(SNIPPETS)
        .collect()
}

/// Whether the item records what happened, or was put away, and is no current knowledge.
fn is_history(item: &Map<String, Value>) -> bool {
    let path = item["path"].as_str().unwrap_or_default();
    ["receipts", "log", "index"].contains(&item["category"].as_str().unwrap_or_default())
        || crate::vault::tidy::archived(path.strip_prefix(PREFIX).unwrap_or(path))
}

struct Found<'a> {
    item: &'a Map<String, Value>,
    /// Its path in the vault it is in.
    path: &'a str,
    company: Option<&'a str>,
    lines: Vec<String>,
    every: bool,
    named: bool,
    held: usize,
}

/// All ranked paths, since a hit may fail the overlap check once clipped.
/// The caller re-reads each candidate in scope and stops at the source cap.
pub(crate) fn paths<'a>(vault: &str, items: &'a [Map<String, Value>], text: &str) -> Vec<&'a str> {
    let out = |item: &Map<String, Value>, _| is_history(item) || !super::list::current(item);
    let (found, _) = ranked(
        vault,
        items,
        None,
        &words_of(text),
        &content_words(text),
        &out,
    );
    found.into_iter().map(|f| f.path).collect()
}

/// The company's notes follow a person's own on ties. Count weak or excluded
/// matches in leftOut when the caller's filter rejects them.
fn ranked<'a>(
    vault: &str,
    items: &'a [Map<String, Value>],
    company: Option<(&'a str, &[&'a Note])>,
    words: &[String],
    content: &[String],
    out: &dyn Fn(&Map<String, Value>, bool) -> bool,
) -> (Vec<Found<'a>>, usize) {
    let content = if words.len() >= PARTIAL_WORDS {
        content
    } else {
        &[]
    };
    let mut found = Vec::new();
    let mut left_out = 0;
    let own = items.iter().map(|item| (item, None));
    let theirs = company.into_iter().flat_map(|(name, notes)| {
        let notes = notes.iter();
        notes.map(move |note| (&note.item, Some((name, *note))))
    });
    for (item, theirs) in own.chain(theirs) {
        if item.contains_key("impactLesson") {
            continue;
        }
        let at = theirs.map_or(item["path"].as_str().unwrap_or_default(), |(_, n)| &n.path);
        let path = at.to_lowercase();
        let (body, lines) = match theirs {
            Some((_, note)) => words_in("markdown", note.text.clone()),
            None => searched(vault, item),
        };
        let all = format!("{path}\n{}", body.to_lowercase());
        let every = words.iter().all(|w| all.contains(w.as_str()));
        let held = content.iter().filter(|w| all.contains(w.as_str())).count();
        if !every && held < PARTIAL_HELD {
            continue;
        }
        if out(item, !every && held * 2 < content.len()) {
            left_out += 1;
            continue;
        }
        let named = words.iter().all(|w| path.contains(w.as_str()));
        found.push(Found {
            item,
            path: at,
            company: theirs.map(|(name, _)| name),
            lines,
            every,
            named,
            held,
        });
    }
    let modified = |f: &Found| f.item["modified"].as_str().unwrap_or_default().to_owned();
    found.sort_by(|a, b| {
        b.every
            .cmp(&a.every)
            .then(b.named.cmp(&a.named))
            .then(b.held.cmp(&a.held))
            .then(a.company.is_some().cmp(&b.company.is_some()))
            .then_with(|| crate::shared::text::collate::locale_cmp(&modified(b), &modified(a)))
    });
    (found, left_out)
}

fn hits(
    vault: &str,
    items: &[Map<String, Value>],
    company: Option<(&str, &[&Note])>,
    text: &str,
    limit: usize,
    out: &dyn Fn(&Map<String, Value>, bool) -> bool,
) -> Value {
    let words = words_of(text);
    let content = content_words(text);
    let (found, left_out) = ranked(vault, items, company, &words, &content, out);
    let total = found.len();
    let hits: Vec<Value> = found
        .iter()
        .take(limit)
        .map(|f| {
            let path = f.item["path"].as_str().unwrap_or_default();
            let kind = f.item["kind"].as_str().unwrap_or_default();
            let mut hit = Map::new();
            hit.insert("path".into(), json!(path));
            hit.insert("kind".into(), json!(kind));
            if let Some(project) = f.item.get("project") {
                hit.insert("project".into(), project.clone());
            }
            hit.insert("title".into(), json!(item_title(f.path, kind)));
            if let Some(company) = f.company {
                hit.insert("company".into(), json!(company));
            }
            let words = if f.every { &words } else { &content };
            hit.insert("matches".into(), Value::Array(matches_in(&f.lines, words)));
            Value::Object(hit)
        })
        .collect();
    json!({"total": total, "truncated": total > limit, "leftOut": left_out, "items": hits})
}

/// `text.toLocaleLowerCase().split(/\s+/).filter(Boolean)`.
pub fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(crate::shared::formats::schema::is_js_space)
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// item.ts `itemTitle`: the file name, a note's without `.md`.
fn item_title(path: &str, kind: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_ascii_lowercase();
    if kind == "markdown" && lower.ends_with(".md") {
        name[..name.len() - 3].to_owned()
    } else {
        name.to_owned()
    }
}

/// `mesa vault search <words...>`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let all = call.values.given("all");
    let limit = match call.values.value("limit") {
        Some(l) if !crate::cli::checks::whole_number(l) => {
            let message = format!("--limit must be a whole number, not {l}");
            return Some(crate::cli::output::usage_error(json, &message));
        }
        Some(l) => crate::shared::formats::schema::js_trim(l)
            .parse::<usize>()
            .unwrap_or(usize::MAX),
        None if all => ALL_LIMIT,
        None => DEFAULT_LIMIT,
    };
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = config["vault"].as_str().unwrap_or_default();
    if limit < 1 {
        let message = format!("the limit must be a positive whole number, not {limit}");
        return Some(crate::cli::output::usage_error(json, &message));
    }
    let text = call.rest("words").join(" ");
    if words_of(&text).is_empty() {
        return Some(crate::cli::output::usage_error(
            json,
            "search the vault for at least one word",
        ));
    }
    let items = match crate::vault::reading::list::listed(call, vault) {
        Some(Ok(items)) => items,
        Some(Err(code)) => return Some(code),
        None => {
            let message = format!("the inventory of {vault} does not read");
            return Some(crate::cli::output::fail(json, "internal", &message));
        }
    };
    let shelf = Shelf::here(call);
    let project = call.values.value("project");
    let kind = call.values.value("type");
    let theirs = shelf.iter().flat_map(|s| s.of_project(project));
    // `listed` answered a bot that does not read.
    let bot = crate::bots::projects::kept_caller(call).ok().flatten();
    // The company's notes of no project are for everyone.
    let theirs = theirs.filter(|n| {
        let on = n.item.get("project").and_then(Value::as_str);
        bot.as_ref()
            .zip(on)
            .is_none_or(|(bot, on)| crate::bots::projects::has(bot, on))
    });
    let of_kind = |n: &&Note| kind.is_none_or(|k| n.item["kind"] == k || n.item["category"] == k);
    let theirs: Vec<&Note> = theirs.filter(of_kind).collect();
    let company = shelf.as_ref().map(|s| (s.company.as_str(), &theirs[..]));
    // A category asked for by its name is wanted whole.
    let category = kind.is_some_and(|k| crate::vault::reading::list::CATEGORIES.contains(&k));
    let out = |item: &Map<String, Value>, weak| {
        !all && (weak || !super::list::current(item) || !category && is_history(item))
    };
    let mut found = hits(vault, &items, company, &text, limit, &out);
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut lines = Vec::new();
    let mut marked = false;
    for hit in list(&found["items"]) {
        let from = hit["company"].as_str().map(|name| format!(", from {name}"));
        marked = marked || from.is_some();
        let from = from.unwrap_or_default();
        lines.push(format!(
            "{} ({}{from})",
            text(&hit["path"]),
            text(&hit["kind"])
        ));
        for m in list(&hit["matches"]) {
            lines.push(format!("  {}: {}", m["line"], text(&m["text"])));
        }
    }
    let total = found["total"].as_u64().unwrap_or(0);
    let count = format!("{total} {}", if total == 1 { "item" } else { "items" });
    let shown = list(&found["items"]).len();
    lines.push(if found["truncated"] == json!(true) {
        format!("{shown} of {count}")
    } else {
        count
    });
    if let Some(n) = found["leftOut"].as_u64().filter(|n| *n > 0) {
        let more = format!(
            "{n} left out (receipts, the log, the index, archive/, superseded decisions, weak matches): --all searches them too"
        );
        found["more"] = json!(more);
        lines.push(more);
    }
    if let Some(bot) = &bot {
        let projects = crate::bots::projects::of(bot);
        lines.push(format!(
            "only notes of {}: you are kept to your projects",
            projects.join(", ")
        ));
        found["projects"] = json!(projects);
    }
    if marked {
        found["about"] = json!(ABOUT);
        lines.push(ABOUT.into());
    }
    if let Some(why) = shelf.and_then(|s| s.problem) {
        lines.push(format!("! {why}"));
        found["problem"] = json!(why);
    }
    Some(crate::cli::output::say_data(
        json,
        &found,
        &lines.join("\n"),
    ))
}

#[cfg(test)]
mod tests {
    // What the Decision model weighs is found by a whole goal, which few notes hold half of.
    #[test]
    fn two_words_of_a_goal_find_knowledge_and_no_history() {
        let dir = std::env::temp_dir().join(format!("mesa-search-{}", std::process::id()));
        let paths = ["wiki/tides.md", "receipts/tides.md", "archive/tides.md"];
        for path in paths {
            std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
            std::fs::write(dir.join(path), "The harbour lantern.\n").unwrap();
        }
        let vault = dir.to_string_lossy();
        let items = crate::vault::reading::list::inventory(&vault).unwrap();
        let goal = "Paint the harbour lantern before every winter ferry timetable changes";
        let found = super::paths(&vault, &items, goal);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, ["wiki/tides.md"]);
    }
}
