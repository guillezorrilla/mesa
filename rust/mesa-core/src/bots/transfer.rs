//! `mesa bots export` and `mesa bots import`: a bot written to a file for another person, and made
//! from one with everything that acts switched off. Both show what is in the file first.

use std::io::{IsTerminal, Read};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::automations::rules;
use crate::bots::command::shown;
use crate::bots::create::{self, New};
use crate::bots::crew::{self, Crew};
use crate::bots::{bot_file, note, note_text, proactive, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

const LEFT_OUT: &str = "Not in it: its memory, chats, reports and readings, its permission mode, keys, project paths and the profile's name.";
/// The largest file an import or `--lessons` reads.
const BYTES: u64 = 512 * 1024;

/// Asks the person whether to go on after `said`, what the file holds: `--yes` is their yes, and
/// with no terminal to ask on nothing is done without it.
fn agreed(call: &Call, said: &str, question: &str) -> Result<(), Failure> {
    if call.values.given("yes") {
        return Ok(());
    }
    if call.json || !std::io::stdin().is_terminal() {
        let message = "look at what is in the file with --check, then confirm with --yes";
        return Err(Failure::usage(message));
    }
    eprintln!("{said}\n");
    if crate::decisions::guardrail_gate::confirm(question) {
        return Ok(());
    }
    Err(Failure::usage("nothing was written"))
}

/// The text of the file at `path`.
fn text_of(path: &Path) -> Result<String, Failure> {
    let unread = || Failure::usage(format!("{} cannot be read as text", path.display()));
    let file = std::fs::File::open(path).map_err(|_| unread())?;
    let mut text = String::new();
    let read = file.take(BYTES + 1).read_to_string(&mut text);
    if read.map_err(|_| unread())? as u64 > BYTES {
        let message = format!("{} is larger than 512 KB", path.display());
        return Err(Failure::usage(message));
    }
    Ok(text)
}

/// What takes out of a text what must not leave the profile: each project's folder becomes its
/// name, the profile's folder one with no name, the home folder `~`, and a key `***`.
pub(crate) fn stripped(call: &Call, config: &Value) -> Result<impl Fn(&str) -> String, Failure> {
    let registry = crate::profile::context::path_of(call, "registry");
    let projects = crate::projects::registry::registry_read(Path::new(&registry))?;
    let mut folders: Vec<(String, String)> = projects
        .iter()
        .filter_map(|p| {
            Some((
                p["path"].as_str()?.to_owned(),
                p["name"].as_str()?.to_owned(),
            ))
        })
        .collect();
    // The longest first, as one can be inside another.
    folders.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    let redactor = crate::vault::save::Redactor::of(config);
    let own = redactor.whole(&crate::profile::context::path_of(call, "root"));
    Ok(move |text: &str| {
        let mut text = redactor.whole(text);
        for (path, name) in &folders {
            text = text.replace(&redactor.whole(path), name);
        }
        text.replace(&own, "~/.mesa/<profile>")
    })
}

pub(crate) fn export(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    crew::refuse_from_a_bot(&Crew::load(call)?, "writing a bot to a file")?;
    let bot = store::get(call, call.arg("name"))?;
    let name = bot["name"].as_str().unwrap_or_default();
    let lessons = match call.values.value("lessons") {
        Some(given) if Path::new(given).is_file() => text_of(Path::new(given))?,
        given => given.unwrap_or_default().to_owned(),
    };
    let file = bot_file::of(
        &bot,
        note_text::purpose(&note::body(&config, name)?),
        &rules::of_bot(call, name)?,
        &bot_file::lessons(&lessons)?,
    );
    let file = bot_file::texts(&file, &stripped(call, &config)?);
    let out = crate::shared::state::absolute(call.flag("out"))?;
    if std::fs::symlink_metadata(&out).is_ok() {
        return Err(Failure::usage(format!(
            "{out} is there already: pick another name"
        )));
    }
    let said = format!("{}{LEFT_OUT}", crate::shared::yaml::write(&file, None));
    let mut data = json!({"bot": name, "file": out, "contents": file, "written": false});
    if call.values.given("check") {
        return Ok(say_data(call.json, &data, &said));
    }
    agreed(call, &said, &format!("Write this to {out}?"))?;
    let text = format!("{}\n", crate::shared::js_json::pretty(&file));
    crate::shared::state::written(Path::new(&out), text.as_bytes(), 0o644)?;
    data["written"] = json!(true);
    Ok(say_data(call.json, &data, &format!("{said}\nwrote {out}")))
}

/// What an import makes of a file, and what it leaves out as this Mesa has no use for it.
pub(crate) struct Plan {
    fields: Vec<(&'static str, String)>,
    goals: Vec<Value>,
    pub rules: Vec<Value>,
    lessons: Vec<String>,
    pub skipped: Vec<String>,
}

/// The fields `file` hints at that a bot here can have, added to `fields` each on its own; why not
/// for the others.
fn hinted(
    file: &Value,
    fields: &mut Vec<(&'static str, String)>,
    works: impl Fn(&[(&str, String)]) -> Result<Value, Failure>,
) -> Vec<String> {
    let mut skipped = Vec::new();
    let mut skills: Vec<&str> = Vec::new();
    let hints = ["agent", "model", "effort"]
        .into_iter()
        .filter_map(|key| Some((key, file[key].as_str()?)));
    let given = file["skills"].as_array().into_iter().flatten();
    let given = given.filter_map(|skill| Some(("skills", skill.as_str()?)));
    for (key, value) in hints.chain(given) {
        fields.push((key, value.to_owned()));
        let tried = works(fields);
        if tried.is_err() || key == "skills" {
            fields.pop();
        }
        match tried {
            Err(refused) => skipped.push(format!("{key} {value}: {}", refused.message)),
            Ok(_) if key == "skills" => skills.push(value),
            Ok(_) => {}
        }
    }
    fields.push(("skills", skills.join(",")));
    skipped
}

/// The rules and check-ins of `file` for `bot`, all off and asking before a run, and those left out.
pub(crate) fn rules_of(
    call: &Call,
    file: &Value,
    bot: &Value,
) -> Result<(Vec<Value>, Vec<String>), Failure> {
    let all = crate::profile::context::path_of(call, "automations");
    let mut all = rules::rules(Path::new(&all))?;
    let here = all.len();
    let name = bot["name"].as_str().unwrap_or_default();
    let (checkins, unknown) = bot_file::checkins(file);
    let mut skipped: Vec<String> = unknown
        .iter()
        .map(|preset| format!("check-in {preset}: this Mesa has none"))
        .collect();
    let own = file["rules"].as_array().into_iter().flatten();
    let own = own.map(|given| bot_file::rule(bot, given));
    let presets = checkins
        .iter()
        .map(|(preset, cron)| proactive::rule(bot, preset, cron));
    for mut rule in own.chain(presets) {
        let said = rule["name"].as_str().unwrap_or_default().to_owned();
        rule["enabled"] = json!(false);
        rule["guardrail"] = json!("ask");
        if rules::position(&all, &said).is_some() {
            rule["name"] = json!(format!("{name} {said}"));
        }
        let checked = match rules::position(&all, rule["name"].as_str().unwrap_or_default()) {
            Some(_) => Err(Failure::usage("its name is in use")),
            None => rules::valid(call, &rule),
        };
        match checked {
            Ok(rule) => all.push(rule),
            Err(refused) => skipped.push(format!("rule {said}: {}", refused.message)),
        }
    }
    Ok((all.split_off(here), skipped))
}

/// What `file` becomes as the bot `name` on `--project`; changes nothing.
pub(crate) fn plan(call: &Call, config: &Value, file: &Value, name: &str) -> Result<Plan, Failure> {
    let purpose = file["purpose"].as_str().unwrap_or_default();
    note::checked_purpose(config, purpose)?;
    let bots = store::list(call)?;
    if store::position(&bots, name).is_some() || note::exists(config, name) {
        let message =
            format!("{name} is in use here, as a bot or a note in bots/: pass --name <new>");
        return Err(Failure::usage(message));
    }
    let record = |fields: &[(&str, String)]| {
        let new = New {
            name: Some(name),
            fields: fields.iter().map(|(k, v)| (*k, v.as_str())).collect(),
            ..New::default()
        };
        create::record(call, config, &new, &bots)
    };
    let mut fields = vec![("permissionMode", "ask".to_owned())];
    let project = call.values.value("project");
    fields.extend(project.map(|project| ("project", project.to_owned())));
    // What the person chose must hold before what the file hints at is tried.
    record(&fields)?;
    let mut skipped = hinted(file, &mut fields, record);
    let (rules, left) = rules_of(call, file, &record(&fields)?)?;
    skipped.extend(left);
    let lessons = file["lessons"].as_array().into_iter().flatten();
    let lessons: Vec<&str> = lessons.filter_map(Value::as_str).collect();
    Ok(Plan {
        fields,
        goals: bot_file::goals(file)?,
        rules,
        lessons: bot_file::lessons(&lessons.join("\n"))?,
        skipped,
    })
}

/// The whole of `file`, what of it is skipped, and how the bot `name` starts.
pub(crate) fn whole(call: &Call, file: &Value, name: &str, skipped: &[String]) -> String {
    let mut said = crate::shared::yaml::write(file, None);
    for skipped in skipped {
        said.push_str(&format!("skipped {skipped}\n"));
    }
    said.push_str(&format!(
        "The bot {name} gets this on {}, in the permission mode that asks, with every rule and check-in switched off and asking before a run.",
        call.values.value("project").unwrap_or("no project")
    ));
    said
}

/// The bot `name` made of `file` as `plan` has it: the bot as `mesa bots show` has it, and the receipt.
pub(crate) fn made(
    call: &Call,
    config: &Value,
    (file, name): (&Value, &str),
    plan: &Plan,
) -> Result<(Value, note::Recorded), Failure> {
    let new = New {
        name: Some(name),
        purpose: file["purpose"].as_str().or(Some("")),
        fields: plan.fields.iter().map(|(k, v)| (*k, v.as_str())).collect(),
        ..New::default()
    };
    let day = crate::shared::local_time::today();
    let (bot, _, recorded) = create::made(call, config, &new, |bot, body| {
        bot["goals"] = json!(plan.goals);
        if let Some(bot) = bot.as_object_mut() {
            bot.shift_remove("setup");
        }
        for lesson in &plan.lessons {
            note_text::add_memory(body, &format!("{day}: {lesson}"));
        }
    })?;
    for rule in &plan.rules {
        rules::replaced(call, &Value::Null, rule)?;
    }
    let mut data = shown(config, bot)?;
    data["rules"] = json!(plan.rules);
    data["skipped"] = json!(plan.skipped);
    Ok((data, recorded))
}

pub(crate) fn import(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    crew::refuse_from_a_bot(&Crew::load(call)?, "making a bot")?;
    let path = crate::shared::state::absolute(call.arg("file"))?;
    let file = bot_file::read(&text_of(Path::new(&path))?)?;
    let name = call.values.value("name").or(file["name"].as_str());
    let name = name.unwrap_or_default();
    let plan = plan(call, &config, &file, name)?;
    let said = whole(call, &file, name, &plan.skipped);
    if call.values.given("check") {
        let data = json!({"name": name, "contents": file, "skipped": plan.skipped, "made": false});
        return Ok(say_data(call.json, &data, &said));
    }
    agreed(call, &said, &format!("Make the bot {name} from this file?"))?;
    let (data, recorded) = made(call, &config, (&file, name), &plan)?;
    Ok(crate::receipts::write::recorded(
        call.json,
        data,
        &format!("{said}\nmade bot {name}"),
        recorded,
    ))
}
