//! lib/redact.ts: what Mesa writes never holds a key value, a secret-named field, or the home
//! folder. The one owner of those rules here (`redactText`, `redactPayload`, `redactWhole`).

/// What a redacted value becomes.
pub const REDACTED: &str = "***";

/// `redactText`: every secret of 4 characters or more replaced by `***`.
pub fn text(text: &str, secrets: &[String]) -> String {
    secrets
        .iter()
        .filter(|s| s.encode_utf16().count() >= 4)
        .fold(text.to_owned(), |t, s| t.replace(s.as_str(), REDACTED))
}

/// The home folder, or its dashed form Claude uses in project folder names, as `~`
/// (`home(?=/|$)|dashed(?=-|$)`).
pub fn home(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_owned();
    }
    let dashed = home.replace('/', "-");
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = |n: usize| rest[n..].chars().next();
        if rest.starts_with(home) && matches!(after(home.len()), None | Some('/')) {
            out.push('~');
            rest = &rest[home.len()..];
        } else if rest.starts_with(&dashed) && matches!(after(dashed.len()), None | Some('-')) {
            out.push('~');
            rest = &rest[dashed.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// `redactWhole`: text as it leaves the profile's logs for the vault or an agent, the home folder
/// as `~` and key values as `***`, nothing cut.
pub fn whole(text: &str, home_dir: &str, secrets: &[String]) -> String {
    self::text(&home(text, home_dir), secrets)
}
