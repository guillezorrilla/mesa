//! What code names, and which line defines a name: rules over text alone, for any language.

/// The most names looked up.
const NAMES: usize = 12;

/// Words before a name that say it is defined there.
pub(super) const DEFINES: [&str; 20] = [
    "fn",
    "function",
    "func",
    "fun",
    "def",
    "class",
    "struct",
    "enum",
    "trait",
    "interface",
    "type",
    "record",
    "object",
    "module",
    "mod",
    "protocol",
    "extension",
    "macro_rules",
    "union",
    "namespace",
];
/// Those that define a name for the whole file only at its margin.
pub(super) const VALUES: [&str; 4] = ["const", "static", "let", "var"];
pub(super) const BEFORE: [&str; 10] = [
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "final",
    "async",
    "override",
    "abstract",
    "export",
];
/// Words of the languages themselves, that nothing defines.
const PLAIN: [&str; 61] = [
    "and",
    "any",
    "as",
    "async",
    "await",
    "bool",
    "boolean",
    "break",
    "case",
    "catch",
    "continue",
    "crate",
    "default",
    "else",
    "false",
    "final",
    "finally",
    "for",
    "from",
    "guard",
    "impl",
    "import",
    "int",
    "match",
    "mut",
    "new",
    "nil",
    "none",
    "None",
    "Option",
    "Result",
    "Vec",
    "not",
    "null",
    "number",
    "Ok",
    "Err",
    "Some",
    "private",
    "protected",
    "pub",
    "public",
    "return",
    "self",
    "Self",
    "string",
    "String",
    "str",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "undefined",
    "use",
    "usize",
    "void",
    "where",
    "while",
    "with",
];

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
}

/// The names `code` calls, writes as a type or a constant, or defines. A local says what it is nearby.
pub(super) fn names(code: &str) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    for word in words(code) {
        let named = word.len() > 2 && !word.starts_with(|c: char| c.is_ascii_digit());
        let plain = [&PLAIN[..], &DEFINES, &VALUES]
            .iter()
            .any(|of| of.contains(&word));
        if !named || plain || found.contains(&word) {
            continue;
        }
        if word.starts_with(|c: char| c.is_ascii_uppercase())
            || code.contains(&format!("{word}("))
            || code.lines().any(|line| defines(line, word))
        {
            found.push(word);
        }
    }
    found.truncate(NAMES);
    found
}

/// Whether `line` defines `name`.
pub(super) fn defines(line: &str, name: &str) -> bool {
    let all: Vec<&str> = words(line).collect();
    let Some(at) = all.iter().position(|word| *word == name) else {
        return false;
    };
    let called = line.contains(&format!("{name}("));
    let margin = !line.starts_with(char::is_whitespace);
    match at.checked_sub(1).map(|before| all[before]) {
        Some(before) if DEFINES.contains(&before) => true,
        // `static mut NAME`
        Some("mut") => margin && all.contains(&"static"),
        Some(before) if VALUES.contains(&before) && !called => margin,
        // Go's `func (h *Harbor) Ring(`, and a method with a type before its name.
        Some(_) if called => {
            line.starts_with("func (")
                || (BEFORE.contains(&all[0])
                    && !line.contains('=')
                    && !line.trim_end().ends_with(';'))
        }
        _ => false,
    }
}

/// The endings of languages that call each other.
const TOGETHER: [&[&str]; 3] = [
    &[
        "ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "vue", "svelte",
    ],
    &["java", "kt", "kts"],
    &["c", "h", "cc", "cpp", "hpp", "m", "mm", "swift"],
];

/// The endings of the files that may call `path` or be called by it; none when it has no ending.
pub(super) fn endings(path: &str) -> Vec<&str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((_, ending)) = name.rsplit_once('.') else {
        return Vec::new();
    };
    let together = TOGETHER.iter().find(|all| all.contains(&ending));
    together.map_or(vec![ending], |all| all.to_vec())
}

/// How much of `path` the line of `code` that imports `name` says.
pub(super) fn imported(code: &str, name: &str, path: &str) -> usize {
    let imports = |line: &&str| {
        ["use ", "import ", "from ", "require("]
            .iter()
            .any(|word| line.contains(word))
            && words(line).any(|word| word == name)
    };
    let said: Vec<&str> = code.lines().filter(imports).flat_map(words).collect();
    path.split(['/', '.'])
        .filter(|part| said.contains(part))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_definition_is_told_from_a_use() {
        for line in [
            "pub(crate) fn ring(bell: &Bell) {",
            "export async function ring(bell) {",
            "func (h *Harbor) ring(n int) {",
            "    public static void ring(int n) {",
            "export const ring = (n) => n;",
        ] {
            assert!(defines(line, "ring"), "{line}");
        }
        for line in [
            "    ring(2);",
            "    const ring = 2;",
            "    return ring(2);",
            "    static final int n = ring(2);",
        ] {
            assert!(!defines(line, "ring"), "{line}");
        }
    }

    #[test]
    fn names_are_what_the_code_calls_or_defines() {
        let code = "    let tide = harbor.ring(Bell::new(2)); // 42 if tide";
        assert_eq!(names(code), ["ring", "Bell"]);
        assert_eq!(names("const dock = quay;"), ["dock"]);
    }

    #[test]
    fn an_import_says_which_definition_is_meant() {
        let code = "use crate::git::command::{git, said};\nimport { ring } from '@harbor/core';";
        assert_eq!(imported(code, "git", "src/git/command.rs"), 2);
        assert_eq!(imported(code, "ring", "packages/core/bell.ts"), 1);
        assert_eq!(imported(code, "ring", "apps/bell.ts"), 0);
    }

    #[test]
    fn a_file_is_looked_for_in_the_languages_it_calls() {
        assert!(endings("src/bell.tsx").contains(&"js"));
        assert_eq!(endings("src/bell.rs"), ["rs"]);
        assert!(endings("v1.2/Makefile").is_empty());
    }
}
