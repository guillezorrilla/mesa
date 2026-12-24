//! `mesa prs show` and `prs drafts` (prs/service.ts `show` over github-show.ts `showGithub` and
//! bitbucket-show.ts `showBitbucket`): one pull request read in full, its row in my bucket, its
//! detail, my threads with the latest verdict a review round gave each, my pending drafts and its
//! files. A review's start and the phone's PR screen read it here too.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::list::{Failure as ReadFailure, Pr};
use crate::prs::reach::{Reached, gh_graphql, repo_vars, twg, unwrap};

/// github-show.ts's QUERY, PR_FACTS appended as core sends it.
const QUERY: &str = "query($owner: String!, $name: String!, $number: Int!) {
  viewer { login }
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      ...PrFacts
      body baseRefName headRefOid additions deletions
      autoMergeRequest { mergeMethod }
      files(first: 100) { nodes { path additions deletions } }
      head: commits(last: 1) { nodes { commit { statusCheckRollup { state contexts(first: 50) { nodes {
  __typename
  ... on CheckRun { name status conclusion detailsUrl }
  ... on StatusContext { context state targetUrl }
} } } } } }
      reviewThreads(first: 100) {
        nodes { id path line comments(last: 50) { nodes { id body } } }
      }
      pending: reviews(states: PENDING, first: 1) {
        nodes { id body comments(first: 100) { nodes { id path line body replyTo { id } } } }
      }
    }
  }
}
";

/// SUMMARY_PREFIX: a summary draft's id is its pending review's, marked.
pub const SUMMARY_PREFIX: &str = "review:";

/// One PR read in full (reader.ts `PrRead`): who I am, its facts, and its detail in core's key
/// order (body, base, headRef, additions, deletions, checks, checkList, autoMerge, drafts, files),
/// with every thread (author included) apart.
pub struct PrRead {
    pub me: String,
    pub pr: Pr,
    pub detail: Map<String, Value>,
    pub threads: Vec<Value>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let number = crate::prs::reach::number(call.one("number")?);
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let data = match read(call, &at, number) {
        Ok(data) => data,
        Err(failure) => return Some(failure.answer(json)),
    };
    if call.name == "prs drafts" {
        let drafts = data["drafts"].clone();
        return Some(say_data(json, &drafts, &draft_lines(&drafts).join("\n")));
    }
    Some(say_data(json, &data, &text(&data)))
}

/// service.ts `read`: the PR through the reached project's provider as `mesa prs show` gives it.
pub fn read(call: &Call, at: &Reached, number: f64) -> Result<Value, Failure> {
    read_with(call, at, number).map(|(detail, _)| detail)
}

/// `read`, and the ref on origin a review fetches its head from.
pub fn read_with(call: &Call, at: &Reached, number: f64) -> Result<(Value, String), Failure> {
    let read = if at.provider == "github" {
        show_github(&at.repo, number)
    } else {
        show_bitbucket(&at.repo, number)
    };
    let PrRead {
        me,
        pr,
        detail,
        threads,
    } = unwrap(at.cli(), read)?;
    let invalid = || unwrap::<()>(at.cli(), Err(("invalid-data", None))).unwrap_err();
    let (bucket, since) = crate::prs::list::bucket(&pr, &me).ok_or_else(invalid)?;
    let verdicts = verdicts(call, &at.project, number);
    let mut out = json!({"project": at.project, "provider": at.provider, "number": pr.number,
        "title": pr.title, "url": pr.url, "branch": pr.branch, "updatedAt": pr.updated_at,
        "author": pr.author_name, "bucket": bucket, "since": since, "state": pr.state});
    let head_ref = detail["headRef"].as_str().unwrap_or_default().to_owned();
    for (k, v) in detail {
        out[k] = v;
    }
    let mine: Vec<Value> = threads
        .into_iter()
        .filter(|t| t["author"] == me.as_str())
        .map(|mut t| {
            if let Some(v) = t["id"].as_str().and_then(|id| verdicts.get(id)) {
                t["verdict"] = v.clone();
            }
            t
        })
        .collect();
    out["threads"] = json!(mine);
    Ok((out, head_ref))
}

/// verdicts.ts `prVerdicts(...).latest`: each thread's latest verdict, less its thread and time.
/// shortcut: a verdicts file that does not read is read as none; core refuses it.
fn verdicts(call: &Call, project: &str, number: f64) -> Map<String, Value> {
    let mut latest = Map::new();
    let Some(dir) = crate::profile::context::path(call, "prs") else {
        return latest;
    };
    let file = std::path::Path::new(&dir).join(project).join(format!(
        "{}.json",
        crate::shared::formats::js_json::number_text(number)
    ));
    let read = crate::shared::state::read_json(&file).flatten();
    for v in read
        .iter()
        .flat_map(|r| r["verdicts"].as_array().into_iter().flatten())
    {
        let (Some(thread), Some(map)) = (v["thread"].as_str(), v.as_object()) else {
            continue;
        };
        let mut kept = map.clone();
        kept.shift_remove("thread");
        kept.shift_remove("at");
        latest.insert(thread.to_owned(), Value::Object(kept));
    }
    latest
}

/// The CLI's text: where it stands, the facts, my threads, my drafts, its files.
fn text(d: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let n = |v: &Value| {
        v.as_f64()
            .map(crate::shared::formats::js_json::number_text)
            .unwrap_or_default()
    };
    let drafts = d["drafts"].as_array().cloned().unwrap_or_default();
    let status = if !drafts.is_empty() {
        let count = drafts.len();
        let plural = if count == 1 { "" } else { "s" };
        let submit = if d["provider"] == "github" {
            "Submit on GitHub"
        } else {
            "Finish review in Bitbucket"
        };
        format!("{count} pending draft{plural}: {submit}")
    } else {
        match d["bucket"].as_str().unwrap_or_default() {
            "done" => "Done",
            "need" => "Needs your review",
            "updated" => "Updated since your review",
            "waiting" => "Waiting on the author",
            _ => "Not for you",
        }
        .to_owned()
    };
    let checks = d["checks"].as_str().unwrap_or("none");
    let mut lines = vec![
        format!("#{} {}", n(&d["number"]), s(&d["title"])),
        status,
        format!(
            "{} \u{b7} {} -> {} \u{b7} +{} -{} \u{b7} checks {checks}",
            s(&d["author"]),
            s(&d["branch"]),
            s(&d["base"]),
            n(&d["additions"]),
            n(&d["deletions"])
        ),
        s(&d["url"]),
        String::new(),
        "Your threads:".into(),
    ];
    let threads = d["threads"].as_array().cloned().unwrap_or_default();
    if threads.is_empty() {
        lines.push("  none".into());
    }
    for t in &threads {
        let state = if t["resolved"] == true {
            "resolved"
        } else {
            "open"
        };
        let mut line = format!("  {state}  {}  {}", place(t), first(&t["body"]));
        if t["lastReply"].is_object() {
            let r = &t["lastReply"];
            line.push_str(&format!("\n    {}: {}", s(&r["author"]), first(&r["body"])));
        }
        lines.push(line);
    }
    lines.extend([String::new(), "Pending drafts:".into()]);
    lines.extend(draft_lines(&d["drafts"]).iter().map(|l| format!("  {l}")));
    lines.extend([String::new(), "Files:".into()]);
    let files: Vec<Vec<String>> = d["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            vec![
                format!("+{}", n(&f["additions"])),
                format!("-{}", n(&f["deletions"])),
                s(&f["path"]),
            ]
        })
        .collect();
    lines.extend(indented(&files));
    lines.join("\n")
}

/// `columns(rows, '  ')`.
fn indented(rows: &[Vec<String>]) -> Vec<String> {
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    crate::cli::columns::columns(&cells)
        .into_iter()
        .map(|l| format!("  {l}").trim_end().to_owned())
        .collect()
}

/// A body's first line.
fn first(body: &Value) -> String {
    body.as_str()
        .unwrap_or_default()
        .split('\n')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// buckets.ts `commentPlace`: `path:line`, the file alone, or the review summary.
pub fn place(c: &Value) -> String {
    match c["path"].as_str().filter(|p| !p.is_empty()) {
        Some(path) => match c["line"].as_f64().filter(|l| *l != 0.0) {
            Some(line) => format!(
                "{path}:{}",
                crate::shared::formats::js_json::number_text(line)
            ),
            None => path.to_owned(),
        },
        None => "Review summary".into(),
    }
}

/// `draftLines`: each draft's id, place and first line, or that there are none.
fn draft_lines(drafts: &Value) -> Vec<String> {
    let drafts = drafts.as_array().cloned().unwrap_or_default();
    if drafts.is_empty() {
        return vec!["No pending drafts.".into()];
    }
    let rows: Vec<Vec<String>> = drafts
        .iter()
        .map(|d| {
            vec![
                d["id"].as_str().unwrap_or_default().to_owned(),
                place(d),
                first(&d["body"]),
            ]
        })
        .collect();
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    crate::cli::columns::columns(&cells)
}

pub(super) fn nodes(v: &Value) -> Option<&Vec<Value>> {
    v.as_object()?.get("nodes")?.as_array()
}

pub(super) fn text_of(v: &Value, k: &str) -> Option<String> {
    Some(v.as_object()?.get(k)?.as_str()?.to_owned())
}

/// A nullable integer.
pub(super) fn line_of(v: &Value) -> Option<Value> {
    match v {
        Value::Null => Some(Value::Null),
        Value::Number(n) if n.as_f64()?.fract() == 0.0 => Some(v.clone()),
        _ => None,
    }
}

/// `Login`: a deleted account is `ghost`.
pub(super) fn login(v: &Value) -> Option<String> {
    match v.get("author")? {
        Value::Null => Some("ghost".into()),
        a => text_of(a, "login"),
    }
}

/// `orderChecks`: failing, pending, passing, skipped; by name within.
pub(super) fn order_checks(mut checks: Vec<Value>) -> Vec<Value> {
    let rank = |c: &Value| {
        ["failing", "pending", "passing", "skipped"]
            .iter()
            .position(|s| c["state"] == *s)
    };
    checks.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            crate::shared::text::collate::locale_cmp(
                a["name"].as_str().unwrap_or_default(),
                b["name"].as_str().unwrap_or_default(),
            )
        })
    });
    checks
}

/// A check with its link when it is one plain HTTPS link (`checkLink`).
pub(super) fn check(name: &str, state: &str, url: Option<&str>) -> Value {
    let mut c = json!({"name": name, "state": state});
    if let Some(url) = url.filter(|u| !u.is_empty() && crate::prs::list::https_url(u)) {
        c["url"] = json!(url);
    }
    c
}

/// One context of a GitHub commit's rollup (a check run or a commit status) as a check.
pub(super) fn github_check(c: &Value) -> Option<Value> {
    let (name, word, url) = if c["__typename"] == "CheckRun" {
        let done = c["status"] == "COMPLETED";
        let word = if done { c["conclusion"].as_str() } else { None };
        (text_of(c, "name")?, word, c["detailsUrl"].as_str())
    } else {
        (
            text_of(c, "context")?,
            c["state"].as_str(),
            c["targetUrl"].as_str(),
        )
    };
    let state = match word.unwrap_or_default() {
        "SUCCESS" | "NEUTRAL" => "passing",
        "FAILURE" | "ERROR" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => "failing",
        "CANCELLED" | "SKIPPED" | "STALE" => "skipped",
        _ => "pending",
    };
    Some(check(&name, state, url))
}

/// One of a Bitbucket commit's build statuses as a check.
pub(super) fn bitbucket_check(s: &Value) -> Value {
    let name = s["name"].as_str().or(s["key"].as_str()).unwrap_or("status");
    let state = match s["state"].as_str() {
        Some("SUCCESSFUL") => "passing",
        Some("FAILED" | "STOPPED") => "failing",
        _ => "pending",
    };
    check(name, state, s["url"].as_str())
}

/// `rollUp`: one failing fails them, one running keeps them pending; null with none.
pub(super) fn rolled_up(checks: &[Value]) -> Value {
    let has = |state: &str| checks.iter().any(|c| c["state"] == state);
    if checks.is_empty() {
        Value::Null
    } else if has("failing") {
        json!("failing")
    } else if has("pending") {
        json!("pending")
    } else {
        json!("passing")
    }
}

/// The comment at the top of the Bitbucket thread that holds comment `id` of `all`.
pub(super) fn root_of(all: &[Value], id: &Value) -> Value {
    let parent_of = |id: &Value| {
        all.iter()
            .find(|c| c["id"] == *id)
            .map(|c| c["parent"]["id"].clone())
    };
    let mut at = id.clone();
    let mut hops = 0;
    while let Some(up) = parent_of(&at).filter(|u| !u.is_null()) {
        if hops >= 100 {
            break;
        }
        at = up;
        hops += 1;
    }
    at
}

/// `showGithub`: one GitHub PR in full through one `gh api graphql` call.
pub fn show_github(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let facts = &crate::prs::list::QUERY[crate::prs::list::QUERY
        .find("fragment PrFacts")
        .unwrap_or(0)..];
    let query = format!("{QUERY}{facts}");
    let (owner, name) = repo_vars(repo);
    let raw = gh_graphql(
        &query,
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    github_read(&raw).ok_or(("invalid-data", None))
}

fn github_read(raw: &Value) -> Option<PrRead> {
    let data = raw.get("data")?;
    let me = text_of(data.get("viewer")?, "login")?;
    let node = data.get("repository")?.get("pullRequest")?;
    let pr = crate::prs::list::to_pr(node, &me)?;
    let int = |k: &str| {
        node.get(k)
            .filter(|v| v.as_f64().is_some_and(|n| n.fract() == 0.0))
            .cloned()
    };
    let auto = match node.get("autoMergeRequest")? {
        Value::Null => Value::Null,
        a => match a.get("mergeMethod")?.as_str()? {
            m @ ("MERGE" | "SQUASH" | "REBASE") => json!(m.to_lowercase()),
            _ => return None,
        },
    };
    let files = match node.get("files")? {
        Value::Null => Vec::new(),
        f => nodes(f)?
            .iter()
            .map(|f| Some(json!({"path": text_of(f, "path")?, "additions": f.get("additions")?.as_i64()?, "deletions": f.get("deletions")?.as_i64()?})))
            .collect::<Option<Vec<_>>>()?,
    };
    let rollup = match nodes(node.get("head")?)?.first() {
        Some(n) => match n.get("commit")?.get("statusCheckRollup")? {
            Value::Null => None,
            r => Some(r),
        },
        None => None,
    };
    let checks = match rollup.and_then(|r| r["state"].as_str()) {
        Some("SUCCESS") => json!("passing"),
        Some("FAILURE" | "ERROR") => json!("failing"),
        Some("PENDING" | "EXPECTED") => json!("pending"),
        _ => Value::Null,
    };
    let mut check_list = Vec::new();
    if let Some(r) = rollup {
        for c in nodes(r.get("contexts")?)? {
            check_list.push(github_check(c)?);
        }
    }
    // A reply names the comment it answers; the detail names threads.
    let mut thread_of: Vec<(String, String)> = Vec::new();
    let mut threads = Vec::new();
    for t in nodes(node.get("reviewThreads")?)? {
        let id = text_of(t, "id")?;
        let path = text_of(t, "path")?;
        let line = line_of(t.get("line")?)?;
        let resolved = t.get("isResolved")?.as_bool()?;
        let comments = nodes(t.get("comments")?)?;
        let mut said = Vec::new();
        for c in comments {
            thread_of.push((text_of(c, "id")?, id.clone()));
            if text_of(c, "state")? != "PENDING" {
                said.push((login(c)?, text_of(c, "body")?));
            }
        }
        let Some((first, replies)) = said.split_first() else {
            continue;
        };
        let mut row = json!({"id": id, "author": first.0, "path": path, "line": line,
            "body": first.1, "resolved": resolved});
        if let Some(last) = replies.iter().rfind(|r| r.0 == pr.author) {
            row["lastReply"] = json!({"author": last.0, "body": last.1});
        }
        threads.push(row);
    }
    let mut drafts = Vec::new();
    if let Some(review) = nodes(node.get("pending")?)?.first() {
        let id = text_of(review, "id")?;
        let body = text_of(review, "body")?;
        if !crate::shared::formats::schema::js_trim(&body).is_empty() {
            drafts.push(json!({"id": format!("{SUMMARY_PREFIX}{id}"), "path": null, "line": null, "body": body}));
        }
        for c in nodes(review.get("comments")?)? {
            let cid = text_of(c, "id")?;
            let mut d = json!({"id": cid, "path": text_of(c, "path")?, "line": line_of(c.get("line")?)?,
                "body": text_of(c, "body")?});
            match c.get("replyTo")? {
                Value::Null => {}
                r => {
                    let to = text_of(r, "id")?;
                    let found = |k: &str| {
                        thread_of
                            .iter()
                            .find(|(c, _)| c == k)
                            .map(|(_, t)| t.clone())
                    };
                    d["replyTo"] = json!(found(&cid).or_else(|| found(&to)).unwrap_or(to));
                }
            }
            drafts.push(d);
        }
    }
    let mut detail = Map::new();
    detail.insert("body".into(), json!(text_of(node, "body")?));
    detail.insert("base".into(), json!(text_of(node, "baseRefName")?));
    detail.insert("headRef".into(), json!(format!("pull/{}/head", pr.number)));
    if let Some(sha) = node.get("headRefOid").and_then(Value::as_str) {
        detail.insert("headSha".into(), json!(sha));
    }
    detail.insert("additions".into(), int("additions")?);
    detail.insert("deletions".into(), int("deletions")?);
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(order_checks(check_list)));
    detail.insert("autoMerge".into(), auto);
    detail.insert("drafts".into(), json!(drafts));
    detail.insert("files".into(), json!(files));
    Some(PrRead {
        me,
        pr,
        detail,
        threads,
    })
}

/// `showBitbucket`: who I am and the PR with its comments, and its diffstat, through `twg`.
pub fn show_bitbucket(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let n = crate::shared::formats::js_json::number_text(number);
    // Read together in core: every read runs before any is judged.
    let who = twg(&["whoami"]);
    let got = twg(&[
        "bitbucket",
        "pull-requests",
        "get",
        &n,
        "--comments",
        "--statuses",
        "--repo",
        repo,
    ]);
    let stat = twg(&["bitbucket", "pull-requests", "diffstat", &n, "--repo", repo]);
    let me = crate::prs::bitbucket::me_of(&who?).ok_or(("invalid-data", None))?;
    let raw = got?;
    let files = diffstat(&stat?).ok_or(("invalid-data", None))?;
    bitbucket_read(&raw, &me, files).ok_or(("invalid-data", None))
}

/// Diffstat: each file's path (an added one has no `old`, a deleted one no `new`) and counts.
fn diffstat(raw: &Value) -> Option<Vec<Value>> {
    raw.as_array()?
        .iter()
        .map(|f| {
            let side = |k: &str| match f.get(k) {
                None | Some(Value::Null) => Some(None),
                Some(s) => Some(Some(text_of(s, "path")?)),
            };
            let path = side("new")?.or(side("old")?).unwrap_or_default();
            Some(json!({"path": path, "additions": f.get("lines_added")?.as_i64()?, "deletions": f.get("lines_removed")?.as_i64()?}))
        })
        .collect()
}

fn bitbucket_read(raw: &Value, me: &str, files: Vec<Value>) -> Option<PrRead> {
    let pr = crate::prs::bitbucket::facts(raw, me)?;
    let author_id = pr.author.clone();
    let id_text = |v: &Value| v.as_f64().map(crate::shared::formats::js_json::number_text);
    let user = |c: &Value| crate::prs::bitbucket::user(c.get("user")?);
    let all = raw.get("_comments")?.as_array()?;
    let posted: Vec<&Value> = all
        .iter()
        .filter(|c| c["deleted"] != true && c["pending"] != true)
        .collect();
    let ms = |c: &Value| {
        c["created_on"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_offset_ms)
    };
    let mut last: Vec<(Value, &Value)> = Vec::new();
    for c in &posted {
        if c["parent"].is_null() || user(c)? != author_id {
            continue;
        }
        let root = root_of(all, &c["id"]);
        match last.iter_mut().find(|(r, _)| *r == root) {
            Some(seen) => {
                if ms(c).zip(ms(seen.1)).is_some_and(|(a, b)| a > b) {
                    seen.1 = c;
                }
            }
            None => last.push((root, c)),
        }
    }
    let mut threads = Vec::new();
    for c in &posted {
        if !c["inline"].is_object() || !c["parent"].is_null() {
            continue;
        }
        let mut row = json!({"id": id_text(&c["id"])?, "author": user(c)?, "path": c["inline"]["path"],
            "line": match &c["inline"]["to"] { Value::Null => Value::Null, v => v.clone() },
            "body": c["content"]["raw"], "resolved": !c["resolution"].is_null()});
        if let Some((_, reply)) = last.iter().find(|(r, _)| *r == c["id"]) {
            row["lastReply"] =
                json!({"author": reply["user"]["display_name"], "body": reply["content"]["raw"]});
        }
        threads.push(row);
    }
    let drafts: Vec<Value> = all
        .iter()
        .filter(|c| c["pending"] == true && c["deleted"] != true && user(c).as_deref() == Some(me))
        .map(draft_of)
        .collect::<Option<_>>()?;
    let check_list: Vec<Value> = raw["_statuses"]
        .as_array()
        .into_iter()
        .flatten()
        .map(bitbucket_check)
        .collect();
    let check_list = order_checks(check_list);
    let checks = rolled_up(&check_list);
    let sum = |k: &str| files.iter().filter_map(|f| f[k].as_i64()).sum::<i64>();
    let mut detail = Map::new();
    detail.insert(
        "body".into(),
        json!(raw["description"].as_str().unwrap_or_default()),
    );
    detail.insert("base".into(), raw["destination"]["branch"]["name"].clone());
    detail.insert("headRef".into(), raw["source"]["branch"]["name"].clone());
    if let Some(sha) = raw["source"]["commit"]["hash"].as_str() {
        detail.insert("headSha".into(), json!(sha));
    }
    detail.insert("additions".into(), json!(sum("additions")));
    detail.insert("deletions".into(), json!(sum("deletions")));
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(check_list));
    detail.insert("autoMerge".into(), Value::Null);
    detail.insert("drafts".into(), json!(drafts));
    detail.insert("files".into(), json!(files));
    Some(PrRead {
        me: me.to_owned(),
        pr,
        detail,
        threads,
    })
}

/// bitbucket-pr.ts `draftOf`: a comment as a draft; no inline anchor is the summary, a parent
/// makes it a reply.
pub fn draft_of(c: &Value) -> Option<Value> {
    let id = crate::shared::formats::js_json::number_text(c.get("id")?.as_f64()?);
    let inline = c.get("inline").filter(|i| i.is_object());
    let mut d = json!({"id": id,
        "path": inline.map_or(Value::Null, |i| i["path"].clone()),
        "line": inline.map_or(Value::Null, |i| match &i["to"] { Value::Null => Value::Null, v => v.clone() }),
        "body": c.get("content")?.get("raw")?.as_str()?});
    if let Some(parent) = c
        .get("parent")
        .and_then(|p| p.get("id"))
        .and_then(Value::as_f64)
    {
        d["replyTo"] = json!(crate::shared::formats::js_json::number_text(parent));
    }
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn github_node() -> Value {
        json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequest": {
            "number": 7, "title": "Tides", "url": "https://github.com/a/b/pull/7", "headRefName": "tides",
            "updatedAt": "2026-01-03T00:00:00Z", "state": "OPEN", "author": {"login": "ann"},
            "reviewRequests": {"nodes": [{"requestedReviewer": {"login": "me"}}]},
            "reviews": {"nodes": []}, "comments": {"nodes": []}, "commits": {"nodes": []},
            "body": "b", "baseRefName": "main", "additions": 3, "deletions": 1,
            "autoMergeRequest": null, "files": {"nodes": [{"path": "a.ts", "additions": 3, "deletions": 1}]},
            "head": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE", "contexts": {"nodes": [
                {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
                {"__typename": "StatusContext", "context": "lint", "state": "SUCCESS", "targetUrl": null}]}}}}]},
            "reviewThreads": {"nodes": [{"id": "T1", "path": "a.ts", "line": 4, "isResolved": false,
                "comments": {"nodes": [
                    {"id": "C1", "body": "why?", "author": {"login": "me"}, "createdAt": "2026-01-01T00:00:00Z", "state": "SUBMITTED"},
                    {"id": "C2", "body": "because", "author": {"login": "ann"}, "createdAt": "2026-01-02T00:00:00Z", "state": "SUBMITTED"}]}}]},
            "pending": {"nodes": [{"id": "R1", "body": " ", "comments": {"nodes": [
                {"id": "C3", "path": "a.ts", "line": 4, "body": "and", "replyTo": {"id": "C1"}}]}}]}
        }}}})
    }

    #[test]
    fn a_github_pr_reads_its_threads_drafts_and_checks() {
        let read = github_read(&github_node()).unwrap();
        assert_eq!(
            read.threads[0]["lastReply"],
            json!({"author": "ann", "body": "because"})
        );
        assert_eq!(
            read.detail["drafts"],
            json!([{"id": "C3", "path": "a.ts", "line": 4, "body": "and", "replyTo": "T1"}])
        );
        assert_eq!(read.detail["checks"], "failing");
        assert_eq!(
            read.detail["checkList"][0],
            json!({"name": "test", "state": "failing", "url": "https://ci/1"})
        );
        assert_eq!(read.detail["headRef"], "pull/7/head");
    }

    #[test]
    fn places_name_the_line_the_file_or_the_summary() {
        assert_eq!(place(&json!({"path": "a.ts", "line": 3})), "a.ts:3");
        assert_eq!(place(&json!({"path": "a.ts", "line": null})), "a.ts");
        assert_eq!(
            place(&json!({"path": null, "line": null})),
            "Review summary"
        );
    }
}
