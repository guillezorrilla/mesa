//! Why a bucket was not used, and where at its provider to mend it.

use serde_json::json;

use super::pages::{BACKBLAZE, CLOUDFLARE};
use super::provider::Provider;
use crate::cli::output::Failure;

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
