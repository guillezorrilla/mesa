//! What a person pasted: the line one of Mesa's commands printed, or a provider's page with a key on
//! it. No refusal repeats any of it.

use serde_json::json;

use super::provider::Provider;
use crate::cli::output::Failure;
use crate::sessions::share::bucket::sigv4::Keys;

/// What was found. A line that only changed a rule has no key.
#[derive(Default)]
pub(super) struct Pasted {
    pub keys: Option<Keys>,
    /// The bucket, its region, its folder, the days and the key's name, from a command's line.
    pub line: Option<[String; 5]>,
    /// From Cloudflare's page: the account the bucket is in, and whether its address is the
    /// European Union's.
    pub account: Option<(String, bool)>,
}

fn bad(message: impl Into<String>) -> Failure {
    Failure::usage(message).with(json!({"reason": "paste"}))
}

pub(super) fn read(provider: Provider, text: &str) -> Result<Pasted, Failure> {
    if text.trim().is_empty() {
        return Ok(Pasted::default());
    }
    match provider {
        Provider::Aws | Provider::Gcs => line(provider, text),
        Provider::R2 => cloudflare(text),
        Provider::B2 => backblaze(text),
    }
}

/// `mesa-bucket:<provider>:<bucket>:<region>:<folder>:<days>:<key>:<access>:<secret>:end`, which a
/// narrow terminal may have broken over lines.
fn line(provider: Provider, text: &str) -> Result<Pasted, Failure> {
    let whole: String = text.split_whitespace().collect();
    let terminal = match provider {
        Provider::Aws => "AWS CloudShell",
        _ => "Google Cloud Shell",
    };
    // The command itself has the line's name in it too, before its values.
    let Some(at) = whole.rfind("mesa-bucket:") else {
        return Err(bad(format!(
            "This is not the line. Copy the last line {terminal} printed: it starts with mesa-bucket."
        )));
    };
    let parts: Vec<&str> = whole[at..].split(':').collect();
    let cut = || {
        bad(format!(
            "The end of the line is missing. Copy the whole line in {terminal} and paste it again."
        ))
    };
    let [
        _,
        from,
        bucket,
        region,
        folder,
        days,
        key,
        access,
        secret,
        end,
    ] = parts[..]
    else {
        return Err(cut());
    };
    if !end.starts_with("end") {
        return Err(cut());
    }
    if from != provider.id() {
        return Err(bad(
            "This line is from another provider. Go back and choose that one.",
        ));
    }
    let keys = match (access, secret) {
        ("", "") => None,
        _ => Some(keys(access, secret).ok_or_else(cut)?),
    };
    Ok(Pasted {
        keys,
        line: Some([bucket, region, folder, days, key].map(str::to_owned)),
        account: None,
    })
}

fn keys(access: &str, secret: &str) -> Option<Keys> {
    let known = |t: &str| (1..=256).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_graphic());
    let name = access.bytes().all(|b| b.is_ascii_alphanumeric());
    (known(access) && known(secret) && name).then(|| Keys {
        access: access.to_owned(),
        secret: secret.to_owned(),
    })
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "\"',;<>()".contains(c))
}

fn is_hex(text: &str, long: usize) -> bool {
    text.len() == long && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Cloudflare shows an Access Key ID (32 hex), a Secret Access Key (64) and the S3 address, whose
/// name starts with the account.
fn cloudflare(text: &str) -> Result<Pasted, Failure> {
    let access = words(text).find(|w| is_hex(w, 32));
    let secret = words(text).find(|w| is_hex(w, 64));
    let account = words(text).find_map(|word| {
        let (before, _) = word.split_once(".r2.cloudflarestorage.com")?;
        let host = before.rsplit('/').next()?;
        let account = host.strip_suffix(".eu").unwrap_or(host);
        is_hex(account, 32).then(|| (account.to_owned(), account != host))
    });
    let missing = |what: &str| {
        bad(format!(
            "{what} is missing. Copy everything on Cloudflare's page with the key, down to the address at the end."
        ))
    };
    let access = access.ok_or_else(|| missing("The Access Key ID"))?;
    let secret = secret.ok_or_else(|| missing("The Secret Access Key"))?;
    Ok(Pasted {
        keys: keys(access, secret),
        line: None,
        account: Some(
            account.ok_or_else(|| missing("The address that ends in r2.cloudflarestorage.com"))?,
        ),
    })
}

/// Backblaze shows a keyID (25 hex, or 12 for the master key) and an applicationKey (31, from K).
fn backblaze(text: &str) -> Result<Pasted, Failure> {
    let secret = words(text).find(|w| {
        let known = |b: u8| b.is_ascii_alphanumeric() || b"+/=_-".contains(&b);
        w.len() == 31 && w.starts_with('K') && w.bytes().all(known)
    });
    let access = words(text).find(|w| is_hex(w, 25));
    if access.is_none() && words(text).any(|w| is_hex(w, 12)) {
        return Err(bad(
            "This is the master key, which can do everything. Make a new application key and paste that.",
        ));
    }
    let missing = |what: &str| {
        bad(format!(
            "{what} is missing. Copy both the keyID and the applicationKey from Backblaze's page."
        ))
    };
    let access = access.ok_or_else(|| missing("The keyID"))?;
    let secret = secret.ok_or_else(|| missing("The applicationKey"))?;
    Ok(Pasted {
        keys: keys(access, secret),
        ..Pasted::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no(provider: Provider, text: &str) -> String {
        let said = read(provider, text).err().unwrap().message;
        assert!(!said.contains("tide"), "{said}");
        said
    }

    #[test]
    fn a_commands_line_is_read_whole_or_not_at_all() {
        let line = "mesa-bucket:aws:lantern:eu-west-1:mesa-shares:8:mesa-shares:AKIATIDE1:tide/secret+1=:end";
        for text in [
            line.to_owned(),
            format!("Done.\n\n  {}\n{}\n~ $ ", &line[..40], &line[40..]),
        ] {
            let found = read(Provider::Aws, &text).unwrap();
            assert_eq!(found.keys.unwrap().secret, "tide/secret+1=");
            assert_eq!(found.line.unwrap()[1], "eu-west-1");
        }
        for cut in [line.len() - 1, line.len() - 4, 60, 20] {
            assert!(
                no(Provider::Aws, &line[..cut]).contains("end of the line"),
                "{cut}"
            );
        }
        assert!(no(Provider::Aws, "tide").contains("starts with mesa-bucket"));
        assert!(no(Provider::Gcs, line).contains("another provider"));
        let rule = "mesa-bucket:gcs:lantern:us:mesa-shares:9:mesa-shares:::end";
        assert!(read(Provider::Gcs, rule).unwrap().keys.is_none());
    }

    #[test]
    fn a_providers_page_gives_its_key() {
        let (id, secret) = ("0a".repeat(16), "1b".repeat(32));
        let page = format!(
            "Token value\nv1.0-tide\nAccess Key ID\n{id}\nSecret Access Key\n{secret}\nhttps://{}.eu.r2.cloudflarestorage.com\n",
            "2c".repeat(16)
        );
        let found = read(Provider::R2, &page).unwrap();
        assert_eq!(found.keys.unwrap().access, id);
        assert_eq!(found.account.unwrap(), ("2c".repeat(16), true));
        let half = format!("{id} {secret}");
        assert!(no(Provider::R2, &half).contains("r2.cloudflarestorage.com"));
        assert!(no(Provider::R2, &id).contains("Secret Access Key"));

        let key = format!(
            "keyID:\n005{}\napplicationKey:\nK005{}",
            "0".repeat(22),
            "t".repeat(27)
        );
        assert!(read(Provider::B2, &key).unwrap().keys.is_some());
        assert!(no(Provider::B2, &key[..40]).contains("applicationKey"));
        assert!(no(Provider::B2, "0123456789ab K").contains("master key"));
    }
}
