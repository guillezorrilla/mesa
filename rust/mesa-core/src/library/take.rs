//! A joined profile takes the newest approved version by itself: asked by the app every few minutes and
//! at each session's start, and used only when it passes the checks (check.rs).

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::check::{self, Good};
use crate::library::place::{Place, Refused, State};
use crate::library::repo::Repo;

pub(crate) fn place(call: &Call) -> Place {
    Place::of(&crate::profile::context::path_of(call, "root"))
}

/// The names of the Skills Mesa ships, which no company Skill may take.
pub(crate) fn shipped() -> Result<Vec<String>, Failure> {
    crate::skills::service::shipped()
}

pub(crate) fn copy(place: &Place) -> Result<Repo, Failure> {
    let open = Repo::open(&place.repo());
    open.ok_or_else(|| Failure::internal("git could not open the library's copy"))
}

/// One look: the repository asked, the newest good version taken, and the state as it is then. What
/// arrived is told once in the Inbox.
pub fn take(call: &Call) -> Result<State, Failure> {
    let place = place(call);
    let asked = place.require()?;
    let repo = copy(&place)?;
    // Asked outside the lock, as a slow host must not hold up a person's own change.
    let reached = repo.fetch(&asked.url);
    let (state, good) = place.alone(|| {
        let mut state = place.require()?;
        if state.url != asked.url {
            return Ok((state, Vec::new()));
        }
        state.checked_at = crate::shared::state::now_iso();
        state.problem = reached.err();
        let good = if state.problem.is_none() {
            newer(&place, &repo, &mut state)?
        } else {
            Vec::new()
        };
        place.save(&state)?;
        Ok::<_, Failure>((state, good))
    })??;
    if let Some(newest) = good.last() {
        tell(call, &state, newest, &good);
    }
    Ok(state)
}

/// The versions after the one in use that passed, the newest now in use.
fn newer(place: &Place, repo: &Repo, state: &mut State) -> Result<Vec<Good>, Failure> {
    let shipped = shipped()?;
    let host = crate::library::host::place(&state.url)
        .map_err(Failure::usage)?
        .host;
    if repo
        .marks()
        .last()
        .is_none_or(|(n, _)| *n <= state.version.number)
    {
        state.refused.clear();
        return Ok(Vec::new());
    }
    // A Skill Mesa ships since then may have the name of one in use: only new versions answer for it.
    let last = check::current(repo, state.version.number, &state.version.commit, &[]);
    let last = match last {
        Ok(last) => last,
        Err(why) => {
            state.problem = Some(why);
            return Ok(Vec::new());
        }
    };
    let walked = check::walk(repo, host, last, &shipped);
    if let Some(newest) = walked.good.last() {
        place.uses(newest)?;
        state.version = newest.into();
        place.link_skills(&state.off)?;
    }
    state.refused = walked
        .refused
        .into_iter()
        .filter(|(n, _)| *n > state.version.number)
        .map(|(number, why)| Refused { number, why })
        .collect();
    Ok(walked.good)
}

fn tell(call: &Call, state: &State, newest: &Good, good: &[Good]) {
    let line = |g: &Good| {
        let by = g.approver.as_deref().unwrap_or_default();
        format!(
            "{}. From {}, approved by {by}.",
            g.title.trim_end_matches('.'),
            g.author
        )
    };
    let title = format!("New in {}: {}", state.name, newest.title);
    let detail: Vec<String> = good.iter().rev().map(line).collect();
    // The version is in use whether or not the Inbox takes the notice; the library lists it too.
    let _ = crate::notifications::inbox::library_notice(
        call,
        &format!("library:{}", newest.commit),
        &crate::notifications::inbox::title(&title),
        &detail.join("\n"),
    );
}

/// `take` started beside a session's start, which does not wait for it.
pub fn beside(profile: &str, profile_root: &str) {
    if !matches!(Place::of(profile_root).joined(), Ok(Some(_))) {
        return;
    }
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let Some(me) = crate::shared::self_path::me() else {
        return;
    };
    // One that does not start is made up for by the app's next look.
    let _ = Command::new(&me[0])
        .args(&me[1..])
        .args(["--profile", profile, "library", "take", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// The library's row in `mesa doctor`, none for a profile that joined none.
pub fn doctor(profile_root: &str) -> Option<Value> {
    let row = |ok: bool, hint: String| json!({"name": "company library", "ok": ok, "hint": hint});
    let state = match Place::of(profile_root).joined() {
        Ok(state) => state?,
        Err(failure) => return Some(row(false, failure.message)),
    };
    let uses = format!("this Mac uses version {}", state.version.number);
    if let Some(problem) = &state.problem {
        return Some(row(
            false,
            format!("{} could not be looked at, {uses}: {problem}", state.name),
        ));
    }
    if !state.refused.is_empty() {
        let why: Vec<String> = state
            .refused
            .iter()
            .map(|r| format!("version {}: {}", r.number, r.why))
            .collect();
        return Some(row(
            false,
            format!("{}: {uses} and refused {}", state.name, why.join("; ")),
        ));
    }
    Some(row(true, String::new()))
}
