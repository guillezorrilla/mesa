//! Findings (CONTEXT.md, Finding): what an agent's session wrote as my Pending drafts on a pull
//! request and I have not decided on, in the profile's `prs/<project>/<number>.findings.json`. A
//! finding names the draft it is; one held back from a review I sent has no pending copy, and its
//! words are here alone. One lock per pull request, held while its drafts change, so no finding is
//! left between a finish's look at them and its submit.

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::reach::Reached;
use crate::prs::show::SUMMARY_PREFIX;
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
}

fn file_of(call: &Call, project: &str, number: f64) -> PathBuf {
    let n = crate::shared::formats::js_json::number_text(number);
    Path::new(&crate::profile::context::path_of(call, "prs"))
        .join(project)
        .join(format!("{n}.findings.json"))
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

    /// `write`, which leaves `words` of the agent in `session` as a draft, kept as a finding. It
    /// is kept before the write, without an id: one whose answer never came is known by its words.
    pub fn leaving<T>(
        &mut self,
        session: &str,
        words: &str,
        score: Value,
        write: impl FnOnce() -> Result<T, Failure>,
        id_of: impl Fn(&T) -> Value,
    ) -> Result<T, Failure> {
        self.rows
            .push(json!({"id": null, "session": session, "score": score, "at": state::now_iso(), "body": words}));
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
        let read = crate::prs::show::fetch(at, number)?;
        let drafts = read.detail["drafts"].as_array();
        let draft = drafts.into_iter().flatten().find(|d| d["id"] == id);
        if let Some(draft) = draft {
            let rows = rows_of(&self.rows, draft);
            if !rows.is_empty() {
                let left = self.without(draft, &rows).unwrap_or_default();
                return Ok(Stand::Pending(rows, left));
            }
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
        };
        for d in drafts {
            let at = rows_of(&self.rows, d);
            if at.is_empty() {
                sorted.mine.push(d.clone());
                continue;
            }
            sorted.undecided.push(d.clone());
            let left = self.without(d, &at).filter(|left| !left.is_empty());
            if let Some(left) = left {
                let mut mine = d.clone();
                mine["body"] = json!(left);
                sorted.mine.push(mine);
            }
        }
        sorted
    }

    /// The words of the review summary `draft` that are not of the rows `at`; none for another
    /// draft, or when an agent's words are no longer in it as they were.
    fn without(&self, draft: &Value, at: &[usize]) -> Option<String> {
        if !is_summary(draft) {
            return None;
        }
        at.iter().try_fold(plain(&draft["body"]), |said, i| {
            let words = plain(&self.rows[*i]["body"]);
            let (before, after) = said.split_once(&words)?;
            let parts = [before.trim_end(), after.trim_start()];
            let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
            Some(parts.join("\n\n"))
        })
    }

    /// Keeps the words and the place of each of the `undecided` drafts, before its pending copy goes.
    pub fn hold(&mut self, undecided: &[Value]) -> Result<(), Failure> {
        for d in undecided {
            let at = rows_of(&self.rows, d);
            let apart = self.without(d, &at).is_some();
            let mut taken = self.take(&at);
            if !apart {
                // All of it is held, as the provider has it now.
                taken.drain(..taken.len().saturating_sub(1));
            }
            for old in taken {
                let mut row = d.clone();
                for key in ["session", "score", "at"] {
                    row[key] = old[key].clone();
                }
                if apart {
                    row["body"] = old["body"].clone();
                }
                row["held"] = json!(true);
                self.rows.push(row);
            }
        }
        self.save()
    }

    /// The review was sent: only what is held back still waits for a decision.
    pub fn sent(&mut self) -> Result<(), Failure> {
        self.rows.retain(|r| r["held"] == true);
        self.save()
    }
}

/// Marks each of `drafts` that is a finding with its `finding`, and gives the ones held back.
/// shortcut: a file that does not read marks nothing; a finish refuses it.
pub(crate) fn mark(call: &Call, project: &str, number: f64, drafts: &mut Value) -> Vec<Value> {
    let rows = read(&file_of(call, project, number)).unwrap_or_default();
    let mut pending = Vec::new();
    for d in drafts.as_array_mut().into_iter().flatten() {
        let at = rows_of(&rows, d);
        if let Some(last) = at.last() {
            d["finding"] = about(&rows[*last]);
        }
        pending.extend(at);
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

/// The rows that are the draft `d`.
fn rows_of(rows: &[Value], d: &Value) -> Vec<usize> {
    (0..rows.len()).filter(|i| is(&rows[*i], d)).collect()
}

/// Whether `row` is the draft `d`. GitHub has one summary for a whole review, so mine and an
/// agent's can be in one draft: a held row is that draft only while its words are in it.
fn is(row: &Value, d: &Value) -> bool {
    let (said, words) = (plain(&d["body"]), plain(&row["body"]));
    let there = if is_summary(d) {
        said.contains(&words)
    } else {
        said == words
    };
    match row["id"].is_null() {
        true => there,
        false => row["id"] == d["id"] && (there || !is_summary(d) || row["held"] != true),
    }
}

fn is_summary(d: &Value) -> bool {
    d["id"]
        .as_str()
        .is_some_and(|id| id.starts_with(SUMMARY_PREFIX))
}

/// A body to compare, as a provider can trim it and change its line ends.
fn plain(body: &Value) -> String {
    let body = body.as_str().unwrap_or_default().replace("\r\n", "\n");
    body.trim().to_owned()
}

fn about(row: &Value) -> Value {
    json!({"session": row["session"], "score": row["score"], "at": row["at"]})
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
