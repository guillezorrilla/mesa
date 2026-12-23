//! What the binary carries so it needs no checkout (as build.sh's single executable did): the
//! skills/ library, and the third-party attributions of the crates it links and the skills it
//! ships, with the app's own (scripts/release/licenses.mjs's file, which build.sh names in
//! MESA_APP_ATTRIBUTIONS), written to OUT_DIR for src/assets.rs.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("out dir"));
    let skills = manifest.join("../../skills");
    println!("cargo:rerun-if-changed={}", skills.display());
    println!("cargo:rerun-if-changed=../Cargo.lock");
    println!("cargo:rerun-if-env-changed=MESA_BUILD");
    println!("cargo:rerun-if-env-changed=MESA_APP_ATTRIBUTIONS");
    let files = skill_files(&skills);
    fs::write(out.join("assets.rs"), assets_rs(&skills, &files)).expect("assets.rs");
    let mut attributions = crates(&manifest);
    attributions.extend(skill_attributions(&skills));
    if let Some(app) = std::env::var_os("MESA_APP_ATTRIBUTIONS") {
        println!("cargo:rerun-if-changed={}", Path::new(&app).display());
        let text = fs::read_to_string(&app).expect("MESA_APP_ATTRIBUTIONS");
        let listed: Vec<Value> = serde_json::from_str(&text).expect("MESA_APP_ATTRIBUTIONS JSON");
        // A crate both mesa and the app link is listed once.
        let id = |v: &Value| (v["source"].clone(), v["name"].clone(), v["version"].clone());
        let known: Vec<_> = attributions.iter().map(id).collect();
        attributions.extend(listed.into_iter().filter(|a| !known.contains(&id(a))));
    }
    attributions.sort_by(|a, b| {
        let key = |v: &Value, k: &str| {
            v[k].as_str()
                .unwrap_or_default()
                .chars()
                .map(order)
                .collect::<Vec<_>>()
        };
        key(a, "name")
            .cmp(&key(b, "name"))
            .then(key(a, "version").cmp(&key(b, "version")))
    });
    let unlicensed: Vec<&str> = attributions
        .iter()
        .filter(|a| a["license"].as_str().is_none_or(str::is_empty))
        .filter_map(|a| a["name"].as_str())
        .collect();
    assert!(
        unlicensed.is_empty(),
        "no license for {}",
        unlicensed.join(", ")
    );
    fs::write(
        out.join("attributions.json"),
        Value::Array(attributions).to_string(),
    )
    .expect("attributions.json");
}

/// localeCompare's order for package names: punctuation, then digits, then letters, case last.
// shortcut: enough for crate and skill names (ASCII); ICU's full collation if others appear.
fn order(c: char) -> (u8, char) {
    match c {
        '_' => (0, c),
        '-' => (1, c),
        '.' => (2, c),
        '0'..='9' => (3, c),
        c if c.is_ascii_alphabetic() => (4, c.to_ascii_lowercase()),
        _ => (5, c),
    }
}

/// Every file under skills/, relative and sorted; dotfiles (.DS_Store) are not the library's.
fn skill_files(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut next = vec![dir.to_path_buf()];
    while let Some(at) = next.pop() {
        for entry in fs::read_dir(&at).expect("skills/") {
            let entry = entry.expect("skills/ entry");
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if entry.file_type().expect("file type").is_dir() {
                next.push(path);
            } else {
                let rel = path.strip_prefix(dir).expect("under skills/");
                found.push(rel.to_str().expect("UTF-8 skill path").to_owned());
            }
        }
    }
    found.sort();
    found
}

/// `SKILLS` (path, bytes) and `SKILLS_STAMP`, which changes with any skill's content.
fn assets_rs(dir: &Path, files: &[String]) -> String {
    use std::hash::{DefaultHasher, Hasher};
    let mut hash = DefaultHasher::new();
    let mut code = String::from("pub const SKILLS: &[(&str, &[u8])] = &[\n");
    for file in files {
        let path = fs::canonicalize(dir.join(file)).expect("skill file");
        hash.write(file.as_bytes());
        hash.write(&fs::read(&path).expect("skill file"));
        writeln!(
            code,
            "    ({file:?}, include_bytes!({:?})),",
            path.display().to_string()
        )
        .ok();
    }
    writeln!(
        code,
        "];\npub const SKILLS_STAMP: &str = \"{:016x}\";",
        hash.finish()
    )
    .ok();
    code
}

/// The license and notice files in a folder, joined (licenses.mjs `licenseText`).
fn license_text(dir: &Path) -> String {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| {
                    let n = n.to_ascii_lowercase();
                    ["license", "licence", "copying", "notice"]
                        .iter()
                        .any(|p| n.starts_with(p))
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .iter()
        .filter_map(|n| fs::read_to_string(dir.join(n)).ok())
        .map(|t| t.trim().to_owned())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The registry crates this binary links (normal dependencies, transitively), on a Mac of either
/// arch or on the Linux it is built for; the path crates are Mesa's own.
fn crates(manifest: &Path) -> Vec<Value> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let built = std::env::var("TARGET").expect("target");
    let targets = match built.contains("linux") {
        true => vec![built.as_str()],
        false => vec!["aarch64-apple-darwin", "x86_64-apple-darwin"],
    };
    let output = Command::new(cargo)
        // Not --offline: a build fetches only its host's crates, and the list needs both Macs'.
        .args(["metadata", "--format-version", "1", "--locked"])
        .args(targets.iter().flat_map(|t| ["--filter-platform", *t]))
        .arg("--manifest-path")
        // The binary's manifest: it links this crate and clap beside it.
        .arg(manifest.join("../mesa-cli/Cargo.toml"))
        .output()
        .expect("cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let meta: Value = serde_json::from_slice(&output.stdout).expect("cargo metadata JSON");
    let packages = meta["packages"].as_array().expect("packages");
    let nodes = meta["resolve"]["nodes"].as_array().expect("nodes");
    let root = meta["resolve"]["root"].as_str().expect("root");
    let mut reached = std::collections::BTreeSet::new();
    let mut next = vec![root];
    while let Some(id) = next.pop() {
        if !reached.insert(id) {
            continue;
        }
        let node = nodes.iter().find(|n| n["id"] == id).expect("node");
        for dep in node["deps"].as_array().into_iter().flatten() {
            let normal = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].is_null());
            if normal {
                next.push(dep["pkg"].as_str().expect("pkg"));
            }
        }
    }
    packages
        .iter()
        .filter(|p| reached.contains(p["id"].as_str().unwrap_or_default()) && !p["source"].is_null())
        .map(|p| {
            let license = match (p["license"].as_str(), p["license_file"].is_string()) {
                (Some(l), _) => l.to_owned(),
                (None, true) => "LicenseRef-file".to_owned(),
                (None, false) => String::new(),
            };
            let dir = Path::new(p["manifest_path"].as_str().expect("manifest_path")).parent().expect("crate dir");
            let text = Some(license_text(dir)).filter(|t| !t.is_empty()).unwrap_or_else(|| license.clone());
            json!({"name": p["name"], "version": p["version"], "license": license, "source": "crate", "text": text})
        })
        .collect()
}

/// Each skill with a LICENSE or NOTICE; its version is the upstream commit it names.
fn skill_attributions(dir: &Path) -> Vec<Value> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("skills/")
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let text = license_text(&dir.join(&name));
            if text.is_empty() {
                return None;
            }
            let license = if text.contains("MIT License") {
                "MIT"
            } else if text.contains("Apache License") {
                "Apache-2.0"
            } else {
                ""
            };
            let version = text
                .split("commit ")
                .skip(1)
                .find_map(|rest| {
                    let hex: String = rest.chars().take(7).collect();
                    (hex.len() == 7 && hex.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))).then_some(hex)
                })
                .unwrap_or_else(|| "vendored".to_owned());
            Some(json!({"name": name, "version": version, "license": license, "source": "skill", "text": text}))
        })
        .collect()
}
