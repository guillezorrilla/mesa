//! `mesa share store guide`: what is made, by one command or on the provider's pages, how to undo it,
//! and which step to go back to when the bucket does not work. Checked against each provider's own
//! documentation on 2026-12-21.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::choice::{Choice, Make};
use super::provider::Provider;
use super::{places, script};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::share::bucket::Bucket;
use crate::sessions::share::link::SITE;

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
            Provider::R2 => format!("A key for {bucket} alone. Cloudflare cannot keep it to one folder, so use this bucket only for shares"),
            _ if c.make == Make::New => format!("A key that can only save, read and delete in its folder {folder}"),
            _ => format!("A key that can only save, read and delete in the folder {folder} of {bucket}"),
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
        Provider::Gcs => Some("You need a project with billing on, and an owner's rights in it."),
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

const BACKBLAZE: &str = "https://secure.backblaze.com/user_signin.htm";
const CLOUDFLARE: &str = "https://dash.cloudflare.com/?to=/:account/r2/overview";
const CLOUDFLARE_BUCKET: &str = "https://dash.cloudflare.com/?to=/:account/r2/:bucket/settings";

/// The steps on the provider's own pages; the words between ** are the names on them.
fn pages(c: &Choice) -> Vec<Value> {
    let Choice {
        bucket,
        folder,
        key,
        ..
    } = c;
    let copy = |label: &str, value: &str| json!([{"label": label, "value": value}]);
    let step = |id: &str, title: &str, opens: &str, url: &str, lines: Vec<String>, copy: Value| {
        json!({
        "id": id, "title": title, "opens": opens, "url": url, "lines": lines, "copy": copy})
    };
    let days = c.days.unwrap_or_default();
    let folder = format!("{folder}/");
    let mut steps = Vec::new();
    let (new, key_too) = (c.make == Make::New, c.make != Make::Rule);
    let rule = c.days.is_some() && c.make != Make::Key;
    let browser = matches!(c.make, Make::New | Make::Have);
    match c.provider {
        Provider::Aws | Provider::Gcs => {}
        Provider::R2 => {
            if new {
                let mut lines = vec!["Press **Create bucket**.".to_owned()];
                if c.place == "eu" {
                    lines.push("Under **Location**, choose **Specify jurisdiction**, then **European Union**.".to_owned());
                }
                lines.push("Paste the name, then press **Create bucket**.".to_owned());
                steps.push(step(
                    "bucket",
                    "Make the bucket",
                    "This opens R2 at Cloudflare.",
                    CLOUDFLARE,
                    lines,
                    copy("Name", bucket),
                ));
            }
            let opens = format!("This opens Cloudflare. If it asks, choose {bucket}.");
            if rule {
                steps.push(step("clean", "Delete old files by themselves", &opens, CLOUDFLARE_BUCKET, vec![
                    "Press **Settings**, and under **Object Lifecycle Rules** press **Add rule**.".to_owned(),
                    format!("Paste the folder, choose to delete after **{days} days**, then press **Save changes**."),
                ], copy("Folder", &folder)));
            }
            if browser {
                let text =
                    json!([{"AllowedOrigins": [SITE], "AllowedMethods": ["GET"]}]).to_string();
                let over = match new {
                    true => "Paste this text over what is there, then press **Save**.",
                    false => {
                        "Paste this text, then press **Save**. If a policy is there already, keep it and add this one to it."
                    }
                };
                steps.push(step(
                    "allow",
                    "Let a browser open your links",
                    &opens,
                    CLOUDFLARE_BUCKET,
                    vec![
                        "Under **CORS Policy**, press **Add CORS policy**, then **JSON**."
                            .to_owned(),
                        over.to_owned(),
                    ],
                    copy("Text to paste", &text),
                ));
            }
            if key_too {
                steps.push(step("key", "Make the key", "This opens R2 at Cloudflare.", CLOUDFLARE, vec![
                    "Next to **API Tokens**, press **Manage**, then **Create Account API token**. If you may not, **Create User API token** works too.".to_owned(),
                    format!("Paste the name. Choose **Object Read & Write**, and only the bucket **{bucket}**."),
                    "Press the create button, and leave that page open: it shows the key once.".to_owned(),
                ], copy("Name", key)));
            }
        }
        Provider::B2 => {
            let opens = "This opens Backblaze. After you sign in, press **Buckets**.";
            if new {
                steps.push(step(
                    "bucket",
                    "Make the bucket",
                    opens,
                    BACKBLAZE,
                    vec![
                        "Press **Create a Bucket**, and paste the name.".to_owned(),
                        "Leave it on **Private**, then press **Create a Bucket**.".to_owned(),
                    ],
                    copy("Name", bucket),
                ));
            }
            if rule {
                steps.push(step("clean", "Delete old files by themselves", opens, BACKBLAZE, vec![
                    format!("On **{bucket}**, press **Lifecycle Settings**, then **Use custom lifecycle rules**."),
                    format!("Paste the folder as the **File Path**. Hide files after **{}** days, and delete them **1** day later.", days.saturating_sub(1)),
                    "Press **Update Bucket**.".to_owned(),
                ], copy("Folder", &folder)));
            }
            if browser {
                steps.push(step(
                    "allow",
                    "Let a browser open your links",
                    opens,
                    BACKBLAZE,
                    vec![
                        format!("On **{bucket}**, press **CORS Rules**."),
                        "Choose to share with **one origin**, and paste the address.".to_owned(),
                        "If it asks which API, choose **Both**, then save.".to_owned(),
                    ],
                    copy("Address", SITE),
                ));
            }
            if key_too {
                let texts =
                    json!([{"label": "Name", "value": key}, {"label": "Folder", "value": folder}]);
                steps.push(step("key", "Make the key", "This opens Backblaze. After you sign in, press **Application Keys**.", BACKBLAZE, vec![
                    "Press **Add a New Application Key**, and paste the name.".to_owned(),
                    format!("Allow access to **{bucket}** only, and choose **Read and Write**."),
                    "Paste the folder as the **File name prefix**, then press **Create New Key**.".to_owned(),
                    "Leave that page open: it shows the key once.".to_owned(),
                ], texts));
            }
        }
    }
    steps
}

/// Where `provider` shows bucket `name`.
pub(super) fn page(provider: Provider, name: &str) -> String {
    match provider {
        Provider::Aws => {
            format!("https://s3.console.aws.amazon.com/s3/buckets/{name}?tab=permissions")
        }
        Provider::Gcs => format!("https://console.cloud.google.com/storage/browser/{name}"),
        Provider::R2 => CLOUDFLARE.to_owned(),
        Provider::B2 => BACKBLAZE.to_owned(),
    }
}

/// Why the bucket was not used, in plain words, and which step mends it.
pub(super) fn refused(provider: Provider, name: &str, why: &Failure) -> Failure {
    let label = provider.label();
    let reason = why
        .details
        .as_ref()
        .and_then(|d| d["reason"].as_str())
        .unwrap_or_default();
    let (message, fix, step) = match reason {
        "public" => {
            let close = match provider {
                Provider::Aws => {
                    "At AWS, open the bucket's Permissions and turn on Block all public access."
                }
                Provider::Gcs => {
                    "At Google Cloud, open the bucket's Permissions and press Prevent public access."
                }
                Provider::B2 => {
                    "At Backblaze, open the bucket's Bucket Settings, choose Private and press Update Bucket."
                }
                Provider::R2 => {
                    "At Cloudflare, open the bucket's Settings and turn off its public access."
                }
            };
            (
                "Everyone can open this bucket, so Mesa does not use it.".to_owned(),
                format!("{close} Then check again."),
                "bucket",
            )
        }
        "credentials" => (
            format!("{label} does not know this key."),
            "Make the key again, and paste all of it.".to_owned(),
            "key",
        ),
        "bucket" | "region" => (
            format!("{label} has no bucket named {name} where Mesa looked."),
            "Check that the name there is exactly the same.".to_owned(),
            "bucket",
        ),
        "permission" => (
            "This key may not save, read and delete files in Mesa's folder.".to_owned(),
            format!("Make a key for {name} that may."),
            "key",
        ),
        "too_much" => (
            why.message.clone(),
            "Mesa does not keep a key like that. Make one as the step says.".to_owned(),
            "key",
        ),
        _ => (why.message.clone(), String::new(), ""),
    };
    let step = match provider.one_command() && !step.is_empty() {
        true => "make",
        false => step,
    };
    let text = format!("{message} {fix}");
    Failure::new(why.code, text.trim()).with(json!({"reason": reason, "title": message, "fix": fix,
        "step": step, "page": page(provider, name)}))
}

/// What is known of the bucket that is set, for Settings: none of it is secret.
pub(in crate::sessions::share) fn set_up(config: &Value) -> Option<Value> {
    let value = &config["sharing"]["bucket"];
    let provider = Provider::of(&Bucket::of(value)?);
    let made = &value["made"];
    let place = made["place"]
        .as_str()
        .or_else(|| value["region"].as_str().filter(|r| *r != "auto"));
    let named = provider
        .zip(place)
        .map(|(provider, place)| places::name(provider, place));
    Some(
        json!({"provider": provider.map(Provider::id), "label": provider.map(Provider::label),
        "place": place, "placeName": named, "days": made["days"], "key": made["key"],
        "page": provider.map(|p| page(p, value["bucket"].as_str().unwrap_or_default()))}),
    )
}
