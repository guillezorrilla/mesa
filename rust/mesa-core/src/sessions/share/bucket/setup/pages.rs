//! The steps on Cloudflare's and Backblaze's own pages, which have no terminal to paste a command in.
//! The names on them were checked in each one's documentation on 2026-12-21.

use serde_json::{Value, json};

use super::choice::{Choice, Make};
use super::provider::Provider;
use crate::sessions::share::link::{SITE, SITES};

pub(super) const BACKBLAZE: &str = "https://secure.backblaze.com/user_signin.htm";
pub(super) const CLOUDFLARE: &str = "https://dash.cloudflare.com/?to=/:account/r2/overview";
const CLOUDFLARE_BUCKET: &str = "https://dash.cloudflare.com/?to=/:account/r2/:bucket/settings";

/// The steps on the provider's own pages; the words between ** are the names on them.
pub(super) fn pages(c: &Choice) -> Vec<Value> {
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
                    json!([{"AllowedOrigins": SITES, "AllowedMethods": ["GET"]}]).to_string();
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
                    format!("Paste the folder as the **File Path**, beside any rule that is there. Hide files after **{}** days, and delete them **1** day later.", days.saturating_sub(1)),
                    "Press **Update Bucket**.".to_owned(),
                ], copy("Folder", &folder)));
            }
            if browser {
                let mut lines = vec![format!("On **{bucket}**, press **CORS Rules**.")];
                if !new {
                    lines.push("If it has custom rules already, leave them and go to the next step: your links then open in Mesa, but not in a browser.".to_owned());
                }
                lines.extend([
                    "Choose to share with **one origin**, and paste the address.".to_owned(),
                    "If it asks which API, choose **Both**, then save.".to_owned(),
                ]);
                steps.push(step(
                    "allow",
                    "Let a browser open your links",
                    opens,
                    BACKBLAZE,
                    lines,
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
