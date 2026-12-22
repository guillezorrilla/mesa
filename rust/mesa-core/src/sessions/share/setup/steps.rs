//! `mesa share store guide`: what is made, how, what it costs and how to undo it. Checked against each
//! provider's own documentation on 2026-12-21.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::choice::{Choice, Make};
use super::pages::{BACKBLAZE, pages};
use super::provider::Provider;
use super::{places, script};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

const PAYS: &str = "The provider bills you, not Mesa, and may ask for a card. A small team usually pays less than a dollar a month.";

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let choice = Choice::of(call)?;
    let provider = choice.provider;
    let command = script::of(&choice);
    let places: Vec<Value> = places::nearest(provider)
        .iter()
        .map(|(id, name)| json!({"id": id, "name": name}))
        .collect();
    let steps = pages(&choice);
    let (alert, alert_at) = alert(provider);
    let data = json!({
        "provider": provider.id(), "label": provider.label(), "make": choice.make.word(),
        "options": choice.value(), "places": places, "unique": provider.unique(),
        "makes": makes(&choice), "needs": needs(provider), "command": command,
        "terminal": terminal(provider), "steps": steps, "undo": undo(&choice), "pays": PAYS,
        "alert": {"label": alert, "url": alert_at},
    });
    let list = |all: &[String]| {
        all.iter()
            .map(|m| format!("  - {m}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let flags = again(&choice);
    let how = match (&command, terminal(provider)) {
        (Some(command), Some(terminal)) => format!(
            "1. Copy this command:\n\n{command}\n2. Paste it in {} ({}), where you are signed in, and press Enter.\n3. Copy the last line it prints, then: mesa share store connect {}",
            terminal["name"].as_str().unwrap_or_default(),
            terminal["url"].as_str().unwrap_or_default(),
            provider.id()
        ),
        _ => {
            let mut text = String::new();
            for (n, step) in steps.iter().enumerate() {
                text.push_str(&format!(
                    "{}. {}: {}\n",
                    n + 1,
                    word(step, "title"),
                    word(step, "url")
                ));
                for line in step["lines"].as_array().into_iter().flatten() {
                    text.push_str(&format!(
                        "   - {}\n",
                        line.as_str().unwrap_or_default().replace("**", "")
                    ));
                }
                for copy in step["copy"].as_array().into_iter().flatten() {
                    text.push_str(&format!(
                        "   {}: {}\n",
                        word(copy, "label"),
                        word(copy, "value")
                    ));
                }
            }
            format!(
                "{text}Then: mesa share store connect {}{flags}",
                provider.id()
            )
        }
    };
    let text = format!(
        "{PAYS}\n\nThis makes, at {}:\n{}\n\n{how}\n\n{}\nTo be warned before costs grow, set {alert}: {alert_at}",
        provider.label(),
        list(&makes(&choice)),
        undo(&choice),
    );
    Ok(say_data(call.json, &data, &text))
}

fn word<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// The flags that say this choice again.
fn again(c: &Choice) -> String {
    let made = match c.make {
        Make::New => "",
        Make::Have => " --have",
        Make::Rule => " --only rule",
        Make::Key => " --only key",
    };
    let days = c
        .days
        .map_or(" --no-delete".to_owned(), |d| format!(" --days {d}"));
    let place = match c.place.as_str() {
        "" => String::new(),
        place => format!(" --place {place}"),
    };
    format!(
        "{made} --bucket {}{place} --folder {}{days} --key {}",
        c.bucket, c.folder, c.key
    )
}

fn makes(c: &Choice) -> Vec<String> {
    let Choice {
        provider,
        bucket,
        folder,
        key,
        ..
    } = c;
    let place = c.place_name();
    let place = place.split(',').next().unwrap_or_default();
    let mut made = Vec::new();
    if c.make == Make::New {
        made.push(match provider {
            Provider::B2 => format!("A private bucket, {bucket}, where your account is"),
            Provider::R2 => format!("A private bucket, {bucket}"),
            _ => format!("A private bucket, {bucket}, in {place}"),
        });
    }
    if c.make != Make::Rule {
        made.push(match provider {
            Provider::R2 => format!("A key, {key}, for {bucket} alone. Cloudflare cannot keep it to one folder, so use this bucket only for shares"),
            _ if c.make == Make::New => format!("A key, {key}, that can only save, read and delete in its folder {folder}"),
            _ => format!("A key, {key}, that can only save, read and delete in the folder {folder} of {bucket}"),
        });
    }
    if let Some(days) = c.days
        && c.make != Make::Key
    {
        made.push(match c.make {
            Make::New => format!("A rule that deletes old files after {days} days"),
            _ => format!("A rule that deletes files in the folder {folder} after {days} days"),
        });
    }
    if matches!(c.make, Make::New | Make::Have) {
        made.push("A rule that lets a browser open your links".to_owned());
    }
    if *provider == Provider::Gcs && c.make != Make::Rule {
        made.push("It turns on Google's IAM service in your project, if it is off".to_owned());
    }
    if c.make != Make::New {
        made.push(match provider.one_command() && c.make != Make::Key {
            true => "Your other files and settings stay as they are. If the bucket has rules of its own, Mesa leaves them and says what to add".to_owned(),
            false => "Your other files and settings stay as they are".to_owned(),
        });
    }
    made
}

fn needs(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::Aws => Some(
            "You need an administrator's rights in the AWS account. An account on AWS's free plan closes after 6 months, and its bucket with it.",
        ),
        Provider::Gcs => Some(
            "You need a project with billing on, and an owner's rights in it. If the terminal shows no project, run this there first: gcloud config set project YOUR_PROJECT_ID",
        ),
        _ => None,
    }
}

fn terminal(provider: Provider) -> Option<Value> {
    match provider {
        Provider::Aws => Some(
            json!({"name": "AWS CloudShell", "url": "https://console.aws.amazon.com/cloudshell/home"}),
        ),
        Provider::Gcs => {
            Some(json!({"name": "Google Cloud Shell", "url": "https://shell.cloud.google.com"}))
        }
        _ => None,
    }
}

fn alert(provider: Provider) -> (&'static str, &'static str) {
    match provider {
        Provider::Aws => (
            "a spending alert at AWS",
            "https://console.aws.amazon.com/cost-management/",
        ),
        Provider::Gcs => (
            "a spending alert at Google Cloud",
            "https://console.cloud.google.com/billing",
        ),
        Provider::R2 => (
            "a spending alert at Cloudflare",
            "https://dash.cloudflare.com/?to=/:account/billing",
        ),
        Provider::B2 => ("a daily cap at Backblaze, under Caps & Alerts", BACKBLAZE),
    }
}

fn undo(c: &Choice) -> String {
    let Choice {
        bucket,
        folder,
        key,
        ..
    } = c;
    let label = c.provider.label();
    let user = match c.provider {
        Provider::Aws => format!("the user {key} under IAM"),
        Provider::Gcs => format!("the service account {key}"),
        _ => format!("the key {key}"),
    };
    let whole = match c.make {
        Make::New => format!("empty and delete the bucket {bucket}, and delete {user}"),
        Make::Key => format!("delete {user}"),
        Make::Have => format!("delete {user}, and the rules named above from the bucket"),
        Make::Rule => format!("delete the bucket's delete rule for {folder}"),
    };
    format!("To undo it, {whole} at {label}.")
}
