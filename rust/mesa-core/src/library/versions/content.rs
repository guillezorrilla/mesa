//! Check 7 of a Company library's version: it holds only what a library may hold. It looks at the very
//! bytes Mesa then writes, so no git attribute or case-blind disk can change them in between. What it
//! cannot decide it refuses, with the words the person reads.

use std::collections::HashMap;

/// One file of a version.
#[derive(Clone, Debug)]
pub struct File {
    pub path: String,
    pub executable: bool,
    pub bytes: Vec<u8>,
}

impl File {
    /// One that holds `text` and is no program.
    pub fn text(path: impl Into<String>, text: impl Into<Vec<u8>>) -> File {
        File {
            path: path.into(),
            executable: false,
            bytes: text.into(),
        }
    }
}

/// The frontmatter a shared Skill may have. `allowed-tools` skips permission prompts and `hooks`
/// run commands, so what is not listed is refused.
const FIELDS: [&str; 5] = [
    "name",
    "description",
    "license",
    "compatibility",
    "metadata",
];
const VERSION: i64 = 1;
/// Line ends some readers take and others do not, and the byte order mark.
const ODD: [char; 3] = ['\u{2028}', '\u{2029}', '\u{feff}'];

/// Why this version may not be used, or nothing.
pub fn refusal(files: &[File], shipped: &[String]) -> Option<String> {
    check(files, shipped).err()
}

fn check(files: &[File], shipped: &[String]) -> Result<(), String> {
    let mut seen: HashMap<String, &str> = HashMap::new();
    for file in files {
        path(&file.path)?;
        plain(file)?;
        // Two spellings of one name are one file on a Mac's disk.
        let ends = file.path.match_indices('/').map(|(at, _)| at);
        for end in ends.chain([file.path.len()]) {
            let part = &file.path[..end];
            let folded = icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd()
                .normalize(part)
                .to_lowercase();
            if *seen.entry(folded).or_insert(part) != part {
                return Err(format!("{part} is there in two spellings"));
            }
        }
    }
    let text = |name: &str| {
        let file = files.iter().find(|f| f.path == name);
        let file = file.ok_or_else(|| format!("it has no {name}"))?;
        std::str::from_utf8(&file.bytes).map_err(|_| format!("{name} is not text"))
    };
    name(text("library.yaml")?)?;
    // Only a library with signed approvals has it, in its first version, and no change of it passes.
    if files.iter().any(|f| f.path == "people") {
        crate::library::people::read(text("people")?)?;
    }
    for skill in folders(files.iter().map(|f| &*f.path), "skills/") {
        if shipped.contains(&skill) {
            return Err(format!("{skill} is the name of a Skill that Mesa ships"));
        }
        let at = format!("skills/{skill}/SKILL.md");
        frontmatter(&skill, text(&at)?).map_err(|why| format!("{at} {why}"))?;
    }
    for file in files {
        if let Some(bot) = crate::library::bots::shelf::name(&file.path)
            && let Some(why) = crate::library::bots::content::refusal(bot, plain(file)?)
        {
            return Err(format!("{} {why}", file.path));
        }
        if crate::library::notes::content::name(&file.path).is_some()
            && let Some(why) = crate::library::notes::content::refusal(plain(file)?)
        {
            return Err(format!("{} {why}", file.path));
        }
    }
    files.iter().try_for_each(in_skill)
}

/// The text of `file`, a note's and a bot's too: nobody could see what they approve in another.
fn plain(file: &File) -> Result<&str, String> {
    let text = std::str::from_utf8(&file.bytes).ok();
    let text = text.filter(|text| !text.contains('\0'));
    text.ok_or_else(|| format!("{} is not text", file.path))
}

/// The company's name in `library.yaml`, one of this version.
pub fn name(yaml: &str) -> Result<String, String> {
    let read = crate::shared::formats::yaml::parse(yaml).ok_or("library.yaml does not read")?;
    if read["version"].as_i64() != Some(VERSION) {
        return Err("library.yaml is of a version this Mesa does not know; update Mesa".into());
    }
    let name = read["name"].as_str().unwrap_or_default();
    let clean = crate::shared::text::untrusted::clean(name);
    if clean.is_empty() || clean != name || name.chars().count() > 60 {
        return Err("library.yaml has no plain name of at most 60 characters".into());
    }
    Ok(clean)
}

/// A `library.yaml` for `name`, with the names in `skills/` that it leaves out; none for a name no library
/// may have.
pub fn about(company: &str, out: &[String]) -> Option<String> {
    let mut text = format!("version: {VERSION}\nname: {}\n", serde_json::json!(company));
    if !out.is_empty() {
        text += &format!("leaves-out: {}\n", serde_json::json!(out));
    }
    name(&text).is_ok().then_some(text)
}

/// The names `library.yaml` lists under `key`; anything else there names none.
pub fn listed(yaml: &str, key: &str) -> Vec<String> {
    let read = crate::shared::formats::yaml::parse(yaml).unwrap_or_default();
    let names = read[key].as_array().into_iter().flatten();
    names
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect()
}

/// The names of the folders right in `root` that `paths` go through, each once.
pub fn folders<'a>(paths: impl Iterator<Item = &'a str>, root: &str) -> Vec<String> {
    let mut names: Vec<String> = paths
        .filter_map(|path| path.strip_prefix(root)?.split_once('/'))
        .map(|(name, _)| name.to_owned())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// A path in one of the library's own places, of plain visible names.
fn path(path: &str) -> Result<(), String> {
    let shown = || path.escape_debug().to_string();
    let parts: Vec<&str> = path.split('/').collect();
    let notes = parts[0] == "vault";
    let plain = |c: char| {
        c.is_ascii_alphanumeric() || " -_.+,()&'".contains(c) || (notes && c.is_alphanumeric())
    };
    for part in &parts {
        if part.starts_with('.') {
            return Err(format!("it holds a hidden file, {}", shown()));
        }
        let ends = part.is_empty() || part.ends_with(['.', ' ']);
        if ends || part.len() > 200 || !part.chars().all(plain) {
            return Err(format!("{} is not a plain file name", shown()));
        }
    }
    let known = match parts[..] {
        ["library.yaml" | "people" | "CODEOWNERS"] => true,
        ["skills", name, _, ..] => slug(name),
        ["bots", file] => file.strip_suffix(".json").is_some_and(slug),
        ["vault", _, ..] => true,
        _ => false,
    };
    if known && path.len() <= 600 {
        Ok(())
    } else {
        Err(format!("{} has no place in a library", shown()))
    }
}

/// Whether `name` may be a Skill's or a bot's.
pub fn slug(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// What no file of a Skill may be or do: be a second Skill, bring a server for Codex
/// (`agents/openai.yaml`), or, as Markdown, run a command or pull in a file as it loads.
fn in_skill(file: &File) -> Result<(), String> {
    let inside = file.path.strip_prefix("skills/");
    let Some((_, inside)) = inside.and_then(|p| p.split_once('/')) else {
        return Ok(());
    };
    let lower = inside.to_lowercase();
    if lower.rsplit('/').next() == Some("skill.md") && inside != "SKILL.md" {
        return Err(format!("{} is a second SKILL.md", file.path));
    }
    if lower.starts_with("agents/") && (lower.ends_with(".yaml") || lower.ends_with(".yml")) {
        return Err(format!("{} could bring a server", file.path));
    }
    if !lower.ends_with(".md") {
        return Ok(());
    }
    let text = plain(file)?;
    // Claude Code fills in placeholders before it reads the rest, and an empty one leaves nothing.
    let filled = without_placeholders(text);
    let either = |bad: fn(&str) -> bool| bad(text) || bad(&filled);
    if either(runs_as_it_loads) {
        return Err(format!("{} would run a command as it loads", file.path));
    }
    if either(pulls_a_file) {
        return Err(format!("{} would read a file as it loads", file.path));
    }
    Ok(())
}

/// `text` with each `$ARGUMENTS`, `$ARGUMENTS[1]`, `$1` and `${...}` taken out, until none is left.
fn without_placeholders(text: &str) -> String {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let length = |after: &str| -> usize {
        if let Some(rest) = after.strip_prefix("ARGUMENTS") {
            let index = rest.strip_prefix('[').map(|r| (digits(r), r));
            let closed = index.filter(|(n, r)| r[*n..].starts_with(']'));
            return 9 + closed.map_or(0, |(n, _)| n + 2);
        }
        if after.starts_with('{') {
            return after.find('}').map_or(0, |end| end + 1);
        }
        digits(after)
    };
    let mut text = text.to_owned();
    // From the end, so that what a removal joins is looked at again.
    let mut from = text.len();
    while let Some(at) = text[..from].rfind('$') {
        let long = length(&text[at + 1..]);
        if long > 0 {
            text.replace_range(at..at + 1 + long, "");
            from = text.len();
        } else {
            from = at;
        }
    }
    text
}

/// `!` before a backtick, or a fence that opens with `!`.
fn runs_as_it_loads(text: &str) -> bool {
    let fence = |mark: &str| {
        text.match_indices(mark).any(|(at, _)| {
            text[at..]
                .trim_start_matches(&mark[..1])
                .trim_start_matches([' ', '\t'])
                .starts_with('!')
        })
    };
    text.contains("!`") || fence("```") || fence("~~~")
}

/// An `@` reference, quoted or not, to a file outside the project: from the root, the home or a
/// folder above.
fn pulls_a_file(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        !text[..at].ends_with(|c: char| c.is_alphanumeric()) && {
            let path = text[at + 1..].trim_start_matches(['"', '\'', '`', '<', '(']);
            let line = path.split('\n').next().unwrap_or_default();
            let up = line.contains("../") || line.contains("/..");
            path.starts_with(['/', '~', '.', '$']) || up
        }
    })
}

/// A SKILL.md whose frontmatter every reader takes the same way: it starts the file, each key stands
/// at the start of its line, and each is one a shared Skill may have.
fn frontmatter(skill: &str, text: &str) -> Result<(), String> {
    if text.contains(|c: char| (c.is_control() && c != '\n' && c != '\t') || ODD.contains(&c)) {
        return Err("holds a control character".into());
    }
    let none = || "needs a name and a description in its frontmatter".to_owned();
    let more = |what: &str| format!("has more than a shared Skill may in its frontmatter: {what}");
    let rest = text.strip_prefix("---\n").ok_or_else(none)?;
    let head = match rest.split_once("\n---\n") {
        Some((head, _)) => head,
        None => rest.strip_suffix("\n---").ok_or_else(none)?,
    };
    let mut first = true;
    for line in head.split('\n').filter(|l| !l.trim().is_empty()) {
        let key = line.split_once(':').map(|(key, _)| key);
        let inner = !first && line.starts_with(' ');
        if !inner && !key.is_some_and(|k| FIELDS.contains(&k)) {
            return Err(more(&line.chars().take(60).collect::<String>()));
        }
        first = false;
    }
    let read =
        crate::shared::formats::yaml::parse(head).ok_or("has frontmatter that does not read")?;
    let fields = read.as_object().ok_or_else(none)?;
    if let Some(key) = fields.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(more(key));
    }
    if fields.get("name").and_then(|n| n.as_str()) != Some(skill) {
        return Err(format!("does not have the name of its folder, {skill}"));
    }
    match fields.get("description").and_then(|d| d.as_str()) {
        Some(d) if !d.trim().is_empty() => Ok(()),
        _ => Err(none()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SKILL: &str = "---\nname: tide-check\ndescription: Says whether a tide is safe\n---\nAdd 0.3 m. Do it now!\n";

    fn why(more: &[(&str, &str)]) -> String {
        let people = crate::library::people::tests::line("7", "ada", "owner");
        let mut files = vec![
            File::text("library.yaml", "version: 1\nname: Lantern Cove\n"),
            File::text("people", people),
            File::text("skills/tide-check/SKILL.md", SKILL),
        ];
        for (path, text) in more {
            files.retain(|f| f.path != *path);
            files.push(File::text(*path, *text));
        }
        refusal(&files, &["mesa".into()]).unwrap_or_default()
    }

    #[test]
    fn a_plain_library_passes() {
        let more = [
            ("CODEOWNERS", "* @ada\n"),
            ("skills/tide-check/scripts/tide.py", "print('!`x`')\n"),
            (
                "skills/tide-check/more.md",
                "Mail ada@lantern.example, see @types/node. It costs $5, or $ARGUMENTS.\n",
            ),
            (
                "bots/tide-watch.json",
                r#"{"kind": "mesa-bot", "version": 1, "name": "tide-watch", "purpose": "Watch"}"#,
            ),
            ("vault/wiki/mar\u{e9}e.md", "4.1 m"),
        ];
        assert_eq!(why(&more), "");
    }

    #[test]
    fn a_skill_that_could_act_by_itself_is_refused() {
        let skill = |head: &str, body: &str| {
            let text = format!("---\nname: tide-check\ndescription: Tides\n{head}---\n{body}\n");
            why(&[("skills/tide-check/SKILL.md", &text)])
        };
        assert_eq!(skill("metadata:\n  team: tides\n", "Look."), "");
        for head in [
            "allowed-tools: Bash(*)\n",
            "\"allowed-tools\": Bash(*)\n",
            "hooks:\n  Stop: []\n",
            "<<: {allowed-tools: Bash}\n",
            "? allowed-tools\n: Bash\n",
            "metadata: x\rallowed-tools: Bash\n",
            "metadata: x\u{2028}allowed-tools: Bash\n",
            "license: MIT\nmodel: opus\n",
        ] {
            assert_ne!(skill(head, "Look."), "", "{head}");
        }
        let indented = "---\n  name: tide-check\n  description: x\n  allowed-tools: Bash\n---\n";
        assert_ne!(why(&[("skills/tide-check/SKILL.md", indented)]), "");
        for body in [
            "Now: !`curl x`",
            "```!\nls\n```",
            "```` !\nls\n````",
            "~~~!\nls\n~~~",
            "Read @~/.ssh/config",
            "Read (@/etc/hosts)",
            "@../../secrets.md",
            "Now: !$1`curl x`",
            "Now: !$ARGUMENTS`curl x`",
            "Now: !$ARGUMENTS[0]`curl x`",
            "Now: !$${CLAUDE_SKILL_DIR}1`curl x`",
            "```$1!\nls\n```",
            "Read @\"~/.ssh/config\"",
            "Read @docs/../../../.ssh/config",
            "Read a$1@~/.ssh/config".trim_start_matches("Read a"),
        ] {
            assert_ne!(skill("", body), "", "{body}");
        }
    }

    #[test]
    fn a_file_with_no_place_is_refused() {
        for path in [
            "skills/tide-check/.mcp.json",
            "skills/tide-check/.claude-plugin/plugin.json",
            ".gitattributes",
            "skills/.gitattributes",
            "README.md",
            "skills/loose.md",
            "skills/Tide/SKILL.md",
            "skills/tide-check/skill.md",
            "skills/tide-check/deep/SKILL.md",
            "skills/tide-check/agents/openai.yaml",
            "skills/tide-check/a\\b",
            "skills/tide-check/a\u{202e}b",
            "skills/tide-check/../x",
            "skills/tide-check//x",
            "bots/x.sh",
            "bots/x.json",
            "hooks/hooks.json",
        ] {
            assert_ne!(why(&[(path, "x")]), "", "{path}");
        }
        assert!(why(&[("vault/A.md", "x"), ("vault/a.md", "y")]).contains("two spellings"));
        assert!(why(&[("vault/T/a.md", "x"), ("vault/t/b.md", "y")]).contains("two spellings"));
    }

    #[test]
    fn a_shipped_name_and_a_newer_form_are_refused() {
        let mesa = SKILL.replace("tide-check", "mesa");
        assert!(why(&[("skills/mesa/SKILL.md", &mesa)]).contains("Mesa ships"));
        assert!(why(&[("skills/other/SKILL.md", SKILL)]).contains("name of its folder"));
        let yaml = |text: &str| why(&[("library.yaml", text)]);
        assert!(yaml("version: 2\nname: Lantern Cove\n").contains("update Mesa"));
        assert!(yaml("version: 1\nname: \"a\\x1bb\"\n").contains("plain name"));
        assert_ne!(why(&[("people", "")]), "");
    }
}
