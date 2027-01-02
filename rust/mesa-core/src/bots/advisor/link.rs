//! Which bots are advisors, which advisor a session has and what it checks, and what an advisor's
//! own sessions may not do.

use serde_json::{Map, Value, json};

use crate::agents::command::{advisor_deny, merge_deny, review_deny};
use crate::bots::advisor::mode;
use crate::bots::crew::Crew;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What an advisor never does: its verdict is all it has.
const NEVER: &[&str] = &[
    "git push",
    "merge",
    "prs create",
    "prs defaults",
    "prs finish",
    "prs merge",
    "prs publish",
    "prs resolve",
    "prs start",
    "reports allow",
    "reports deny",
];

/// New advisors have a mode. Existing review advisors have a line limit.
pub(crate) fn is_advisor(bot: &Value) -> bool {
    bot.get("advisorMode").is_some() || bot.get("advisorLines").is_some()
}

/// A bot of a team, whose work only the person merges (bots/team); any, while the groups do not read.
fn leaves_merge(call: &Call, bot: &Value) -> bool {
    use crate::bots::groups::store;
    store::list(call).map_or(true, |groups| store::in_team(&groups, &bot["id"]))
}

/// What an advisor can hold a session to; both when a link does not say.
pub(crate) const CHECKS: &[&str] = &["plan", "pull-request"];

/// The checks `text` names, comma-separated.
pub(crate) fn checks(text: &str) -> Result<Vec<String>, Failure> {
    let named = text.split(',').map(str::trim).filter(|c| !c.is_empty());
    let mut checks: Vec<String> = Vec::new();
    for check in named {
        if !CHECKS.contains(&check) {
            let message = format!("an advisor checks {}, not {check}", CHECKS.join(", "));
            return Err(Failure::usage(message));
        }
        if !checks.iter().any(|c| c == check) {
            checks.push(check.to_owned());
        }
    }
    Ok(checks)
}

/// The checks listed in `given`, both when it lists none.
pub(super) fn checks_of(given: &Value) -> Vec<String> {
    let given = given.as_array().filter(|given| !given.is_empty());
    match given {
        Some(given) => given
            .iter()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect(),
        None => CHECKS.iter().map(|c| (*c).to_owned()).collect(),
    }
}

/// A session's advisor.
pub(crate) struct Link {
    pub advisor: Value,
    pub checks: Vec<String>,
}

impl Link {
    pub fn name(&self) -> &str {
        self.advisor["name"].as_str().unwrap_or_default()
    }

    pub fn holds(&self, check: &str) -> bool {
        self.checks.iter().any(|c| c == check)
    }
}

/// What is said of the link `own` ({id, checks}) of a session of `agent` whose plan Mesa cannot hold.
/// shortcut: Codex runs a hook only once the person trusts it, and skips it in silence until then
/// (probed with codex-cli 0.177.4, ADR-0039); hold it when it takes a launch's own hook.
pub(crate) fn unheld(agent: &str, own: &Value) -> Option<String> {
    let plan = own["checks"].is_array() && checks_of(&own["checks"]).iter().any(|c| c == "plan");
    (agent != "claude" && plan).then(|| {
        format!(
            "{} is asked for its plan, but Mesa cannot stop it from changing files before the go",
            crate::agents::command::label(agent)
        )
    })
}

/// Puts the advisor of `bot` as it is named in `bots`; refused for one that is no advisor, or itself.
pub(crate) fn checked(bot: &mut Value, bots: &[Value]) -> Result<(), Failure> {
    let Some(named) = bot["advisor"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    if is_advisor(bot) {
        let message = format!(
            "{} is an advisor, and an advisor has none: clear its advisor",
            bot["name"].as_str().unwrap_or_default()
        );
        return Err(Failure::usage(message));
    }
    let advisor = &bots[store::position(bots, &named).ok_or_else(|| store::unknown(&named))?];
    if !is_advisor(advisor) {
        return Err(Failure::usage(format!(
            "{named} is no advisor: make one with mesa bots create <name> --template advisor, or give it a limit (mesa bots set {named} advisorLines 400)"
        )));
    }
    bot["advisor"] = advisor["name"].clone();
    Ok(())
}

/// The bots of `bots` linked to the advisor `name`.
pub(crate) fn advised_by<'a>(bots: &'a [Value], name: &str) -> Vec<&'a str> {
    let linked = bots.iter().filter(|bot| bot["advisor"] == name);
    linked.filter_map(|bot| bot["name"].as_str()).collect()
}

/// The advisor of session `id`: the one it was started with, else its bot's, else its project's.
/// An advisor's own sessions have none.
pub(crate) fn of_session(call: &Call, crew: &Crew, id: &str) -> Result<Option<Link>, Failure> {
    Ok(resolved(&store::list(call)?, crew, id))
}

/// Resolve a group of sessions against one snapshot of the bot assignments.
pub(super) fn resolved(bots: &[Value], crew: &Crew, id: &str) -> Option<Link> {
    if !bots.iter().any(is_advisor) {
        return None;
    }
    let bot = crew.bot_of(id).and_then(|name| store::position(bots, name));
    let bot = bot.map(|at| &bots[at]);
    if bot.is_some_and(is_advisor) {
        return None;
    }
    let own = crew.record(id).and_then(|record| record.get("advisor"));
    let by_id = |own: &Value| {
        let advisor = store::by_id(bots, &own["id"]).filter(|b| is_advisor(b))?;
        Some(Link {
            advisor: advisor.clone(),
            // A running session keeps the checks its plan hook was installed for.
            checks: if advisor.get("advisorMode").is_some() && own.get("checks").is_none() {
                Vec::new()
            } else {
                checks_of(&own["checks"])
            },
        })
    };
    if let Some(own) = own.filter(|own| own["from"] == "session") {
        return by_id(own);
    }
    let of_bot = bot.and_then(|bot| {
        let at = store::position(bots, bot["advisor"].as_str()?)?;
        Some(Link {
            advisor: bots[at].clone(),
            checks: mode::checks(&bots[at], &bot["advisorChecks"]),
        })
    });
    of_bot.or_else(|| own.and_then(by_id))
}

/// The advisor `name`; refused when there is none.
pub(crate) fn named(call: &Call, name: &str) -> Result<Value, Failure> {
    let found = store::list(call)?.into_iter().find(|bot| {
        is_advisor(bot)
            && bot["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(name.trim()))
    });
    found.ok_or_else(|| {
        let message = format!(
            "{name} is no advisor: make one with mesa bots create <name> --template advisor"
        );
        Failure::usage(message)
    })
}

/// What a session about to start keeps of its advisor, and a warning when its project's is not here:
/// the one `asked` for with `--advisor`, else what its `parent` was started with, else its
/// `project`'s (its name and settings), else the advisor that advises it by itself (advises.rs).
pub(crate) fn started(
    call: &Call,
    asked: Option<(&str, Option<&str>)>,
    bot: Option<&Value>,
    parent: Option<&str>,
    project: Option<(&str, &Value)>,
) -> Result<(Option<Value>, Option<String>), Failure> {
    if let Some((name, given)) = asked {
        let crew = Crew::load(call)?;
        let own = crate::profile::context::window_id();
        if let Some(own) = own
            && of_session(call, &crew, &own)?.is_some()
        {
            let message = "a worker has the advisor of the session that starts it: only the person gives it another, or none";
            return Err(Failure::usage(message));
        }
        if name == "none" {
            return Ok((Some(json!({"from": "session"})), None));
        }
        if bot.is_some_and(is_advisor) {
            return Err(Failure::usage("an advisor's own sessions have no advisor"));
        }
        let advisor = named(call, name)?;
        let checks = checks(given.unwrap_or_default())?;
        let own = mode::assignment("session", &advisor, &json!(checks));
        if advisor.get("advisorMode").is_some()
            && !checks.is_empty()
            && own["checks"] != json!(checks)
        {
            return Err(Failure::usage(
                "the chosen Advisor mode does not support these checks",
            ));
        }
        return Ok((Some(own), None));
    }
    if bot.is_some_and(is_advisor) {
        return Ok((None, None));
    }
    if let Some(parent) = parent {
        let crew = Crew::load(call)?;
        if let Some(its) = crew.record(parent).and_then(|r| r.get("advisor")) {
            return Ok((Some(its.clone()), None));
        }
    }
    let setting = project.map(|(_, p)| &p["advisor"]);
    let Some((setting, name)) = setting.and_then(|s| Some((s, s["name"].as_str()?))) else {
        let bots = store::list(call)?;
        let advises = project.and_then(|(name, _)| super::advises::of_project(&bots, name));
        let link = advises.map(|a| mode::assignment("advises", a, &Value::Null));
        return Ok((link, None));
    };
    Ok(match named(call, name) {
        Ok(advisor) => (
            Some(mode::assignment("project", &advisor, &setting["checks"])),
            None,
        ),
        // mesa.yaml is shared: another person's advisor is no reason to start nothing.
        Err(_) => (
            None,
            Some(format!(
                "the project's advisor {name} is no advisor of this profile, so the session has none"
            )),
        ),
    })
}

/// What a session of `link` is told of its advisor when it starts.
pub(crate) fn brief(link: &Link, agent: &str) -> String {
    let name = link.name();
    let mut brief = format!(
        "Advisor: {name}, a bot. Ask it before you ask the person, when you are stuck, or when more than one way would do: mesa advisor ask \"<question>\" [--option \"<text>\"]..., then end your turn; the answer is your next prompt. Put text you quote from a ticket, a pull request or a message in a fenced block."
    );
    if link.advisor.get("advisorMode").is_some() {
        brief.push_str(" Include the decision needed, relevant evidence and tradeoffs. Follow its decision and resume work unless it conflicts with the person's instructions or requires permission. Only the person can grant permission.");
    }
    if link.holds("plan") {
        let until = match agent {
            "claude" => "Mesa refuses your file changes until its go",
            _ => "change nothing until its go",
        };
        brief.push_str(&format!(
            " Before you change a file, read what you need and send your plan: mesa advisor plan '<what you change, how, and how you check it>' (or --file <path>), then end your turn; {until}. A new goal, or another plan, asks again."
        ));
    }
    if link.holds("pull-request") {
        brief.push_str(" It checks your pull request before the person hears of it.");
    }
    if agent == "codex" {
        brief.push(' ');
        brief.push_str(crate::agents::permission_modes::CODEX_SANDBOX_NOTE);
    }
    brief
}

/// The advisor this command runs as, when an advisor's session runs it.
pub(crate) fn caller(call: &Call, crew: &Crew) -> Result<Option<Value>, Failure> {
    let Some(name) = crew.caller_bot() else {
        return Ok(None);
    };
    Ok(store::list(call)?
        .into_iter()
        .find(|bot| bot["name"] == name && is_advisor(bot)))
}

/// Refuses `call` from an advisor's session when it would merge, resolve, publish or push.
pub(crate) fn guard(call: &Call) -> Result<(), Failure> {
    if !NEVER.contains(&call.name.as_str()) || crate::profile::context::window_id().is_none() {
        return Ok(());
    }
    let crew = Crew::load(call)?;
    let bots = store::list(call)?;
    let own = crew
        .caller_bot()
        .and_then(|own| store::position(&bots, own));
    if let Some(own) = own.map(|at| &bots[at]).filter(|own| {
        matches!(call.name.as_str(), "merge" | "prs merge") && leaves_merge(call, own)
    }) {
        let name = own["name"].as_str().unwrap_or_default();
        return Err(Failure::usage(format!(
            "{name} is in a team, where only the person merges: hand them the item (mesa bots items hand <item> --person)"
        )));
    }
    let Some(advisor) = caller(call, &crew)? else {
        return Ok(());
    };
    if call.name.starts_with("reports ") {
        return Err(Failure::usage(
            "an advisor leaves permission prompts to the person",
        ));
    }
    let message = format!(
        "{}, an advisor, never merges, resolves, approves or pushes",
        advisor["name"].as_str().unwrap_or_default()
    );
    Err(Failure::usage(message))
}

/// What Claude Code refuses in a session of `bot`, or of none, with the `review` on its record.
pub(crate) fn deny(
    call: &Call,
    agent: &str,
    bot: Option<&Value>,
    review: Option<&Value>,
) -> Vec<String> {
    match bot.is_some_and(is_advisor) {
        true => advisor_deny(agent),
        false if bot.is_some_and(|bot| leaves_merge(call, bot)) => {
            let mut rules = review_deny(agent, review);
            rules.extend(merge_deny(agent));
            rules
        }
        false => review_deny(agent, review),
    }
}

/// `deny` for the session `record`, started again or copied.
pub(crate) fn deny_again(call: &Call, agent: &str, record: &Map<String, Value>) -> Vec<String> {
    // Only a bot's session has one (bots/crew/workers.rs).
    let bot = || {
        record.get("permissionMode")?;
        let crew = Crew::load(call).ok()?;
        store::get(call, crew.bot_of(record.get("id")?.as_str()?)?).ok()
    };
    deny(call, agent, bot().as_ref(), record.get("review"))
}
