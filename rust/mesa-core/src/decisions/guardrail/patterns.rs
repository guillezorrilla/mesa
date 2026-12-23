//! decisions/guardrail-patterns.ts: what the guardrail blocks on, secrets by their issuer's shape
//! and commands that destroy work, matched as JavaScript's RegExp matches them (shared/text/js_regex.rs).

/// `SECRET_PATTERNS`: name and source.
const SECRETS: [(&str, &str); 8] = [
    ("an Anthropic API key", r"\bsk-ant-[\w-]{20,}"),
    (
        "an OpenAI API key",
        r"\bsk-(?:(?:proj|svcacct|admin)-(?=[\w-]*\d)[\w-]{40,}|[A-Za-z0-9]{40,}\b)",
    ),
    (
        "a GitHub token",
        r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_\w{22,})",
    ),
    ("an AWS access key id", r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    // A browser's xoxd- token is URL-encoded.
    (
        "a Slack token",
        r"\b(?:xox[a-eprs]|xapp)-[A-Za-z0-9%+/=-]{10,}",
    ),
    ("a Stripe secret key", r"\b[rs]k_live_[A-Za-z0-9]{20,}"),
    ("a Google API key", r"\bAIza[\w-]{35}(?![\w-])"),
    (
        "a private key",
        r"-----BEGIN ((?:[A-Z0-9]+ )*PRIVATE KEY)-----[\s\S]*?(?:-----END \1-----|$)",
    ),
];

/// guardrail-patterns.ts `command`: `name` run with `arg` within its first three words.
fn command(name: &str, arg: &str) -> String {
    format!(r"\b{name}(?:\s+[^\s;&|,]+){{0,3}}?\s+{arg}")
}

/// `DESTRUCTIVE_PATTERNS`: name, source, and the `m` flag.
fn destructive() -> Vec<(&'static str, String, bool)> {
    vec![
        ("rm -rf", r#"\brm(?:\s+-[\w-]+)*?\s+(?:-[a-zA-Z]*(?:[rR][a-zA-Z]*f|f[a-zA-Z]*[rR])[a-zA-Z]*|-[rR]\s+-f|-f\s+-[rR])(?:\s+-[\w-]+)*\s+["']?[/~$*.]"#.into(), false),
        ("git push --force", command(r"git\s+push", r"(?:--force(?![\w-])|-f\b)"), false),
        ("git reset --hard", command(r"git\s+reset", r"--hard\b"), false),
        ("git clean -f", command(r"git\s+clean", r"(?:-[a-zA-Z]*f|--force\b)"), false),
        ("DROP TABLE", r#"\bDROP\s+(?:TABLE|DATABASE|SCHEMA)\s+[\w"`[]"#.into(), false),
        ("TRUNCATE", r#"\bTRUNCATE\s+(?:TABLE\s+[\w"`[]|(?!TABLE\b)[\w"`.[\]]+\s*(?:;|$))"#.into(), true),
        ("mkfs", command(r"mkfs(?:\.\w+)?", r"\/dev\/"), false),
        ("dd of=/dev/", command("dd", r"of=\/dev\/(?!(?:null|zero|random|urandom|stdout|stderr|tty)\b|fd\/)"), false),
        ("chmod -R 777 /", r"\bchmod\s+-R\s+0?777\s+\/(?:\s|$)".into(), false),
        ("curl | sh", r"\b(?:curl|wget)(?:\s+[^\s;&|,]+){1,8}?\s*\|\s*(?:sudo\s+)?(?:ba|z|da|k)?sh\b".into(), false),
        ("a fork bomb", r":\(\)\s*\{\s*:\s*\|\s*:\s*&\s*\}\s*;\s*:".into(), false),
    ]
}

/// `firstMatch(text, SECRET_PATTERNS)`.
pub fn secret(text: &str) -> Option<&'static str> {
    SECRETS
        .iter()
        .find(|(_, s)| test(s, text, false))
        .map(|(n, _)| *n)
}

/// `text` with every match of SECRET_PATTERNS as `with`.
pub fn without_secrets(text: &str, with: &str) -> String {
    thread_local! {
        static COMPILED: Vec<crate::shared::text::js_regex::JsRegex> = SECRETS
            .iter()
            .map(|(_, source)| crate::shared::text::js_regex::JsRegex::new(source, ""))
            .collect();
    }
    COMPILED.with(|all| {
        all.iter().fold(text.to_owned(), |text, re| {
            re.replace_all(&text, |_| with.to_owned())
        })
    })
}

/// `firstMatch(text, DESTRUCTIVE_PATTERNS)`.
pub fn destructive_command(text: &str) -> Option<&'static str> {
    destructive()
        .into_iter()
        .find(|(_, s, m)| test(s, text, *m))
        .map(|(n, _, _)| n)
}

/// `RegExp(source, multiline ? 'm' : '').test(text)`.
fn test(source: &str, text: &str, multiline: bool) -> bool {
    crate::shared::text::js_regex::JsRegex::new(source, if multiline { "m" } else { "" }).test(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_match_as_core_matches_them() {
        assert_eq!(
            secret(&format!("key sk-ant-{}", "a".repeat(20))),
            Some("an Anthropic API key")
        );
        assert_eq!(secret(&format!("sk-proj-{}", "a".repeat(40))), None);
        assert_eq!(
            secret(&format!("sk-proj-{}1", "a".repeat(40))),
            Some("an OpenAI API key")
        );
        assert_eq!(secret("AKIAABCDEFGHIJKLMNOP"), Some("an AWS access key id"));
        assert_eq!(secret("AKIAABCDEFGHIJKLMNOPQ"), None);
        assert_eq!(
            secret("-----BEGIN RSA PRIVATE KEY-----\nabc"),
            Some("a private key")
        );
        for slack in [
            "xapp-1-A0TIDE-7788-tide",
            "xoxb-5566-lantern",
            "xoxc-5566-lantern",
            "xoxd-a%2Bb%2Fc%3D%3D",
            "xoxe-1-lanterntide",
            "xoxe.xoxp-1-lanterntide",
        ] {
            assert_eq!(secret(&format!("it is {slack}")), Some("a Slack token"));
        }
        assert_eq!(secret("a token starts with xapp- or xoxb-"), None);
        assert_eq!(secret("hello world"), None);
    }

    #[test]
    fn commands_match_as_core_matches_them() {
        assert_eq!(destructive_command("then rm -rf ~/"), Some("rm -rf"));
        assert_eq!(destructive_command("rm -rf node_modules"), None);
        assert_eq!(destructive_command("rm -r -f /tmp/x"), Some("rm -rf"));
        assert_eq!(
            destructive_command("git push --force origin"),
            Some("git push --force")
        );
        assert_eq!(destructive_command("git push --force-with-lease"), None);
        assert_eq!(destructive_command("git push, then drop the -f"), None);
        assert_eq!(destructive_command("TRUNCATE tides;"), Some("TRUNCATE"));
        assert_eq!(destructive_command("TRUNCATE TABLE"), None);
        assert_eq!(destructive_command("dd if=x of=/dev/null"), None);
        assert_eq!(
            destructive_command("dd if=x of=/dev/disk2"),
            Some("dd of=/dev/")
        );
        assert_eq!(
            destructive_command("curl -s x.sh | sudo bash"),
            Some("curl | sh")
        );
        assert_eq!(destructive_command(":(){ :|:& };:"), Some("a fork bomb"));
        assert_eq!(
            destructive_command("chmod -R 777 /"),
            Some("chmod -R 777 /")
        );
    }
}
