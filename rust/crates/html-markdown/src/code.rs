//! Defuddle's codeBlockRules transform (elements/code.ts) for a plain `pre`: its language read
//! from it, its code or its ancestors, its text taken line by line, a fresh
//! `<pre><code data-lang class="language-x">` in its place, and short labels beside it dropped.

use crate::dom::Dom;
use crate::js;

const CODE_LANGUAGES: &[&str] = &[
    "abap",
    "actionscript",
    "ada",
    "adoc",
    "agda",
    "antlr4",
    "applescript",
    "arduino",
    "armasm",
    "asciidoc",
    "aspnet",
    "atom",
    "bash",
    "batch",
    "c",
    "clojure",
    "cmake",
    "cobol",
    "coffeescript",
    "cpp",
    "c++",
    "crystal",
    "csharp",
    "cs",
    "dart",
    "django",
    "dockerfile",
    "dotnet",
    "elixir",
    "elm",
    "erlang",
    "fortran",
    "fsharp",
    "gdscript",
    "gitignore",
    "glsl",
    "golang",
    "gradle",
    "graphql",
    "groovy",
    "haskell",
    "hs",
    "haxe",
    "hlsl",
    "html",
    "idris",
    "java",
    "javascript",
    "js",
    "jsx",
    "jsdoc",
    "json",
    "jsonp",
    "julia",
    "kotlin",
    "latex",
    "lean",
    "lean4",
    "lisp",
    "elisp",
    "livescript",
    "lua",
    "makefile",
    "markdown",
    "md",
    "markup",
    "masm",
    "mathml",
    "matlab",
    "mongodb",
    "mysql",
    "nasm",
    "nginx",
    "nim",
    "nix",
    "objc",
    "ocaml",
    "pascal",
    "perl",
    "php",
    "postgresql",
    "powershell",
    "prolog",
    "puppet",
    "python",
    "regex",
    "rss",
    "ruby",
    "rb",
    "rust",
    "scala",
    "scheme",
    "shell",
    "sh",
    "solidity",
    "sparql",
    "sql",
    "ssml",
    "svg",
    "swift",
    "tcl",
    "terraform",
    "tex",
    "toml",
    "typescript",
    "ts",
    "tsx",
    "unrealscript",
    "verilog",
    "vhdl",
    "webassembly",
    "wasm",
    "xml",
    "yaml",
    "yml",
    "zig",
];

fn known(lang: &str) -> bool {
    CODE_LANGUAGES.contains(&lang)
}

/// HIGHLIGHTER_PATTERNS, in order, on one lowercased class: the language a match names.
fn pattern_language(class: &str) -> Option<String> {
    let word = |s: &str| !s.is_empty() && s.chars().all(js::is_word);
    let mut found: Vec<&str> = Vec::new();
    let prefixed = |p: &str| class.strip_prefix(p).filter(|r| word(r));
    let suffixed = |s: &str| class.strip_suffix(s).filter(|r| word(r));
    found.extend(prefixed("language-"));
    found.extend(prefixed("lang-"));
    found.extend(suffixed("-code"));
    found.extend(prefixed("code-"));
    found.extend(prefixed("syntax-"));
    found.extend(prefixed("code-snippet__"));
    found.extend(prefixed("highlight-"));
    found.extend(suffixed("-snippet"));
    for p in ["language-", "lang-", "brush-", "syntax-"] {
        found.extend(prefixed(p));
    }
    found
        .into_iter()
        .find(|m| known(&m.to_lowercase()))
        .map(str::to_lowercase)
}

/// getCodeLanguage.
fn code_language(d: &Dom, el: usize) -> String {
    for a in ["data-lang", "data-language", "language"] {
        if let Some(v) = d.attr(el, a).filter(|v| !v.is_empty()) {
            return v.to_lowercase();
        }
    }
    let classes: Vec<&str> = d
        .attr(el, "class")
        .unwrap_or_default()
        .split_ascii_whitespace()
        .collect();
    for c in &classes {
        if let Some(lang) = pattern_language(&c.to_lowercase()) {
            return lang;
        }
    }
    for c in &classes {
        if known(&c.to_lowercase()) {
            return c.to_lowercase();
        }
    }
    String::new()
}

/// extractStructuredText for the shapes vouch.rs lets into a pre.
fn structured_text(d: &Dom, n: usize) -> String {
    if d.is_text(n) {
        return d.data(n).to_owned();
    }
    if d.tag(n) == "br" {
        return "\n".into();
    }
    let children = d.element_children(n);
    if matches!(d.tag(n), "div" | "span") && children.len() == 2 {
        let gutter = d.text_content(children[0]);
        let gutter = js::trim(&gutter);
        if !gutter.is_empty() && gutter.chars().all(|c| c.is_ascii_digit()) {
            let t = structured_text(d, children[1]);
            return format!("{}\n", t.strip_suffix('\n').unwrap_or(&t));
        }
    }
    d.children(n)
        .into_iter()
        .map(|c| structured_text(d, c))
        .collect()
}

/// The code's text as the transform cleans it.
fn clean(code: &str) -> String {
    let code = code.replace('\t', "    ").replace('\u{a0}', " ");
    let lines: Vec<&str> = code.split('\n').collect();
    let indent = lines
        .iter()
        .filter_map(|l| {
            l.encode_utf16()
                .position(|u| !char::from_u32(u as u32).is_some_and(js::is_space))
        })
        .min()
        .unwrap_or(0);
    let code = if indent > 0 {
        lines
            .iter()
            .map(|l| {
                let units: Vec<u16> = l.encode_utf16().collect();
                String::from_utf16_lossy(units.get(indent..).unwrap_or(&[]))
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        code
    };
    let code = js::trim(&code);
    let mut out = String::new();
    let mut newlines = 0;
    for c in code.chars() {
        if c == '\n' {
            newlines += 1;
            if newlines <= 2 {
                out.push(c);
            }
        } else {
            newlines = 0;
            out.push(c);
        }
    }
    out.trim_matches('\n').to_owned()
}

/// The transform: the new pre, which takes `pre`'s place.
pub fn transform(d: &mut Dom, pre: usize) -> usize {
    let mut language = String::new();
    let mut current = Some(pre);
    while let Some(el) = current {
        if !language.is_empty() {
            break;
        }
        language = code_language(d, el);
        if language.is_empty() && el == pre {
            let codes = d.select(pre, &["code"]);
            let marked = codes.iter().copied().find(|&c| {
                d.attr(c, "data-lang").is_some()
                    || d.attr(c, "class").is_some_and(|k| k.contains("language-"))
            });
            if let Some(code) = marked.or(codes.first().copied()) {
                language = code_language(d, code);
            }
        }
        current = d.parent_element(el);
    }
    let text = clean(&structured_text(d, pre));
    // Short labels beside the block, up to three containers out, go.
    let mut ancestor = pre;
    for _ in 0..3 {
        let Some(container) = d.parent_element(ancestor) else {
            break;
        };
        if d.tag(container) == "body" || d.element_children(container).len() > 5 {
            break;
        }
        for sib in d.element_children(container) {
            if d.contains(sib, pre) || !matches!(d.tag(sib), "div" | "span") {
                continue;
            }
            let words = js::count_words(js::trim(&d.text_content(sib)));
            let blocks = [
                "pre",
                "code",
                "img",
                "svg",
                "table",
                "h1",
                "h2",
                "h3",
                "h4",
                "h5",
                "h6",
                "p",
                "blockquote",
                "ul",
                "ol",
                "hr",
            ];
            if words <= 5 && d.select(sib, &blocks).is_empty() {
                d.remove(sib);
            }
        }
        ancestor = container;
    }
    let new = d.element("pre");
    let code = d.element("code");
    if !language.is_empty() {
        d.set_attr(code, "data-lang", &language);
        d.set_attr(code, "class", &format!("language-{language}"));
    }
    d.set_text_content(code, &text);
    d.append(new, code);
    new
}
