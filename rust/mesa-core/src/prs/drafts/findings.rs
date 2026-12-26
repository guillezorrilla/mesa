//! Findings (CONTEXT.md, Finding): what an agent's session wrote as my Pending drafts on a pull
//! request and I have not decided on, in the profile's `prs/<project>/<number>.findings.json`. A
//! finding names the draft it is; one held back from a review I sent has no pending copy, and its
//! words are here alone. One lock per pull request, held while its drafts change, so no finding is
//! left between a finish's look at them and its submit.

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::matching::{claims, cut};
use crate::prs::kept_file::kept_file;
use crate::prs::reach::Reached;
use crate::shared::state::{self, Lock};

/// The waits of 5 ms for another mesa's drafts, or its finish, on the same pull request: a minute.
const TRIES: u32 = 12_000;

/// The findings of one pull request, locked for as long as this lives.
pub(crate) struct Findings {
    file: PathBuf,
    rows: Vec<Value>,
    _lock: Lock,
}

/// What the draft a person decides on is to Mesa.
pub(crate) enum Stand {
    /// Not a finding.
    Mine,
    /// These rows, their pending copy on the provider, and my own words beside them in a summary.
    Pending(Vec<usize>, String),
    /// These rows, held back: their words are in Mesa alone.
    Held(Vec<usize>),
}

/// My drafts as a finish sees them.
pub(crate) struct Sorted {
    /// What it sends; a review summary with an agent's words in it, without them.
    pub mine: Vec<Value>,
    /// What it holds back, each as the provider has it now.
    pub undecided: Vec<Value>,
    /// The rows to hold in their place, made of what is on the provider now.
    held: Vec<Value>,
    /// The rows those are made of.
    from: Vec<usize>,
}

/// An agent's words, about to be left as a draft.
pub(crate) struct Words<'a> {
    pub session: &'a str,
    /// Who that session is (`writer`), as its record can go and the project's agent change.
    pub by: Value,
    pub text: &'a str,
    pub score: Value,
    /// Whether it is on no line and in no thread, when that is known.
    pub general: Option<bool>,
}

/// The agent, name and bot of `session`, null when its record does not say; Claude Code outside Mesa
/// is the agent `claude`.
pub(crate) fn writer(call: &Call, session: &str) -> Value {
    if session == "claude" {
        return json!({"agent": "claude"});
    }
    let Ok(crew) = Crew::load(call) else {
        return Value::Null;
    };
    let record = crew.record(session);
    record.map_or(Value::Null, |r| crate::prs::sessions::named(&crew, r))
}

fn file_of(call: &Call, project: &str, number: f64) -> PathBuf {
    kept_file(call, project, number, "findings.json")
}

fn read(file: &Path) -> Result<Vec<Value>, Failure> {
    let rows = match state::read_json(file) {
        Some(None) => Some(Vec::new()),
        Some(Some(kept)) => kept["findings"].as_array().cloned(),
        None => None,
    };
    rows.ok_or_else(|| {
        let message = format!("{}: does not read as review findings", file.display());
        Failure::new("invalid_config", message)
    })
}

impl Findings {
    pub fn open(call: &Call, project: &str, number: f64) -> Result<Self, Failure> {
        let file = file_of(call, project, number);
        let unwritable = || Failure::internal(format!("{} cannot be written", file.display()));
        let folder = file.parent().ok_or_else(unwritable)?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .map_err(|_| unwritable())?;
        let lock = Lock::wait_file(&file, TRIES)
            .ok_or_else(unwritable)?
            .map_err(|()| {
                let lock = PathBuf::from(format!("{}.lock", file.display()));
                state::locked_by("the review", &lock, "busy")
            })?;
        let rows = read(&file)?;
        Ok(Self {
            file,
            rows,
            _lock: lock,
        })
    }

    fn save(&self) -> Result<(), Failure> {
        let text = crate::shared::formats::js_json::pretty(&json!({"findings": self.rows}));
        state::written(&self.file, format!("{text}\n").as_bytes(), 0o600)
    }

    /// `write`, which leaves `words` as a draft, kept as a finding. It is kept before the write,
    /// without an id: one whose answer never came is known by its words.
    pub fn leaving<T>(
        &mut self,
        words: Words,
        write: impl FnOnce() -> Result<T, Failure>,
        id_of: impl Fn(&T) -> Value,
    ) -> Result<T, Failure> {
        self.rows.push(
            json!({"id": null, "session": words.session, "agent": words.by["agent"], "name": words.by["name"],
                "bot": words.by["bot"], "score": words.score, "at": state::now_iso(),
                "body": words.text, "general": words.general}),
        );
        self.save()?;
        let made = write();
        match &made {
            Ok(draft) => {
                if let Some(last) = self.rows.last_mut() {
                    last["id"] = id_of(draft);
                }
            }
            Err(failure) if failure.code == "usage" => {
                self.rows.pop();
            }
            Err(_) => return made,
        }
        self.save()?;
        made
    }

    /// Where the draft `id` stands; the provider is asked only when the pull request has findings.
    pub fn stand(&self, at: &Reached, number: f64, id: &str) -> Result<Stand, Failure> {
        if self.rows.is_empty() {
            return Ok(Stand::Mine);
        }
        let drafts = crate::prs::show::fetch(at, number)?.drafts();
        let mine = drafts.iter().zip(claims(&self.rows, &drafts));
        if let Some((draft, rows)) = mine.into_iter().find(|(d, _)| d["id"] == id)
            && !rows.is_empty()
        {
            let left = cut(&self.rows, draft, &rows).map(|(left, _)| left);
            return Ok(Stand::Pending(rows, left.unwrap_or_default()));
        }
        let held: Vec<usize> = (0..self.rows.len())
            .filter(|i| self.rows[*i]["held"] == true && self.rows[*i]["id"] == id)
            .collect();
        Ok(if held.is_empty() {
            Stand::Mine
        } else {
            Stand::Held(held)
        })
    }

    /// The draft that the held rows `at` were.
    pub fn draft(&self, at: &[usize]) -> Value {
        held_draft(&at.iter().map(|i| &self.rows[*i]).collect::<Vec<_>>())
    }

    /// The score of the findings `at`, null without one.
    pub fn score(&self, at: &[usize]) -> Value {
        at.last()
            .map_or(Value::Null, |i| self.rows[*i]["score"].clone())
    }

    /// Whether `id` is held back.
    pub fn holds(&self, id: &str) -> bool {
        self.rows.iter().any(|r| r["held"] == true && r["id"] == id)
    }

    /// The findings `at` decided on: they are none any more. What answered them answers `now`, the
    /// draft left again in their place.
    pub fn decide(&mut self, at: &[usize], now: Option<&str>) -> Result<(), Failure> {
        let gone = self.take(at);
        if let (Some(old), Some(now)) = (gone.first(), now) {
            for row in &mut self.rows {
                if !old["id"].is_null() && row["replyTo"] == old["id"] {
                    row["replyTo"] = json!(now);
                }
            }
        }
        self.save()
    }

    fn take(&mut self, at: &[usize]) -> Vec<Value> {
        let mut i = 0;
        self.rows
            .extract_if(.., |_| {
                i += 1;
                at.contains(&(i - 1))
            })
            .collect()
    }

    /// Whether any finding is recorded, on the provider still or not.
    pub fn any(&self) -> bool {
        !self.rows.is_empty()
    }

    pub fn sort(&self, drafts: &[Value]) -> Sorted {
        let mut sorted = Sorted {
            mine: Vec::new(),
            undecided: Vec::new(),
            held: Vec::new(),
            from: Vec::new(),
        };
        for (d, rows) in drafts.iter().zip(claims(&self.rows, drafts)) {
            let Some(last) = rows.last() else {
                sorted.mine.push(d.clone());
                continue;
            };
            sorted.undecided.push(d.clone());
            match cut(&self.rows, d, &rows) {
                Some((left, taken)) => {
                    let own = |i: usize| held_row(d, &self.rows[i], &self.rows[i]["body"]);
                    sorted.held.extend(taken.into_iter().map(own));
                    if !left.is_empty() {
                        let mut mine = d.clone();
                        mine["body"] = json!(left);
                        sorted.mine.push(mine);
                    }
                }
                None => sorted.held.push(held_row(d, &self.rows[*last], &d["body"])),
            }
            sorted.from.extend(rows);
        }
        sorted
    }

    /// Keeps the words and the place of each undecided draft, before its pending copy goes, with
    /// `head`, the commit its lines are of.
    pub fn hold(&mut self, sorted: &Sorted, head: &Value) -> Result<(), Failure> {
        self.take(&sorted.from);
        self.rows.extend(sorted.held.iter().cloned().map(|mut row| {
            row["head"] = head.clone();
            row
        }));
        self.save()
    }

    /// The review was sent: only what is held back still waits for a decision. `posted` has the id
    /// each of my drafts was posted under, for a held answer to one.
    pub fn sent(&mut self, posted: &Map<String, Value>) -> Result<(), Failure> {
        self.rows.retain(|r| r["held"] == true);
        for row in &mut self.rows {
            let now = row["replyTo"].as_str().and_then(|to| posted.get(to));
            if let Some(now) = now.cloned() {
                row["replyTo"] = now;
            }
        }
        self.save()
    }
}

/// How many findings are recorded for the pull request, for the list, which reads no drafts.
pub(crate) fn count(call: &Call, project: &str, number: &Value) -> usize {
    let number = number.as_f64().unwrap_or_default();
    read(&file_of(call, project, number)).map_or(0, |rows| rows.len())
}

/// Who left the findings recorded for the pull request, each once, the last first: `{id, agent}`, with
/// the `name` and `bot` it had then, when known.
pub(crate) fn writers(call: &Call, project: &str, number: f64) -> Vec<Value> {
    let mut all: Vec<Value> = Vec::new();
    let mut rows = read(&file_of(call, project, number)).unwrap_or_default();
    // Held ones go to the end of the file.
    rows.sort_by(|a, b| b["at"].as_str().cmp(&a["at"].as_str()));
    for row in rows {
        if all.iter().any(|w| w["id"] == row["session"]) {
            continue;
        }
        let mut writer = json!({"id": row["session"], "agent": row["agent"]});
        for key in ["name", "bot"] {
            if row[key].is_string() {
                writer[key] = row[key].clone();
            }
        }
        all.push(writer);
    }
    all
}

/// Marks each of `drafts` that is a finding with its `finding`, and gives the ones held back.
/// shortcut: a file that does not read marks nothing; a finish refuses it.
pub(crate) fn mark(call: &Call, project: &str, number: f64, drafts: &mut Value) -> Vec<Value> {
    let rows = read(&file_of(call, project, number)).unwrap_or_default();
    let mut pending = Vec::new();
    let all = drafts.as_array_mut();
    let claimed = claims(&rows, all.as_deref().map_or(&[], Vec::as_slice));
    for (d, claimed) in all.into_iter().flatten().zip(claimed) {
        if let Some(last) = claimed.last() {
            d["finding"] = about(&rows[*last]);
        }
        pending.extend(claimed);
    }
    let mut held: Vec<Vec<&Value>> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if row["held"] != true || pending.contains(&i) {
            continue;
        }
        match held.iter_mut().find(|same| same[0]["id"] == row["id"]) {
            Some(same) => same.push(row),
            None => held.push(vec![row]),
        }
    }
    held.iter().map(|same| held_draft(same)).collect()
}

/// The draft `d`, held back with `body` of it, as the finding `row` is.
fn held_row(d: &Value, row: &Value, body: &Value) -> Value {
    let mut held = d.clone();
    for key in ["session", "agent", "name", "bot", "score", "at"] {
        held[key] = row[key].clone();
    }
    held["body"] = body.clone();
    held["held"] = json!(true);
    held
}

fn about(row: &Value) -> Value {
    let mut about = json!({"session": row["session"], "agent": row["agent"], "score": row["score"], "at": row["at"]});
    if let Some(head) = row.get("head").filter(|_| row["held"] == true) {
        about["head"] = head.clone();
    }
    about
}

/// Held `rows` of one draft as that draft.
fn held_draft(rows: &[&Value]) -> Value {
    let bodies: Vec<&str> = rows.iter().filter_map(|r| r["body"].as_str()).collect();
    let mut d = Map::new();
    for key in ["id", "path", "line", "from", "side", "body", "replyTo"] {
        if let Some(v) = rows[0].get(key) {
            d.insert(key.into(), v.clone());
        }
    }
    d.insert("body".into(), json!(bodies.join("\n\n")));
    d.insert("finding".into(), about(rows[rows.len() - 1]));
    Value::Object(d)
}
