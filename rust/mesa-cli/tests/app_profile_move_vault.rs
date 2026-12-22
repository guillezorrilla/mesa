//! The app cases of the vault of \`mesa profile move\`: a target with none or with this profile's gets one of
//! its own, and the whole vault can be copied, which leaves the old one as it is (ADR-0047).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bots::refused;
use common::moves::{MOVE, four_projects, keys, note, profile, tree};
use serde_json::{Value, json};

/// The profile work, its config naming \`vault\` of the home.
fn target(live: &Live, vault: &str) {
    let config = live.read(".mesa/default/config.yaml");
    let ours = live.home.join("vault").display().to_string();
    let theirs = live.home.join(vault).display().to_string();
    live.write(".mesa/work/config.yaml", &config.replace(&ours, &theirs));
    live.write(".mesa/work/registry.yaml", "projects: []\n");
}

fn go(live: &Live, more: &[&str]) -> Value {
    live.json(&[&MOVE[..], &["--json"], more].concat(), &[])["data"].clone()
}

fn path(live: &Live, of: &str) -> String {
    live.home.join(of).display().to_string()
}

#[test]
fn two_profiles_with_one_vault_get_two_before_anything_is_copied() {
    // The same folder, one in it, and the same one by another name.
    for shared in ["vault", "vault/wiki", "linked"] {
        let live = four_projects();
        std::os::unix::fs::symlink(live.home.join("vault"), live.home.join("linked")).unwrap();
        target(&live, shared);
        let before = profile(&live, "default", "vault");
        let config = live.read(".mesa/work/config.yaml");
        let said = go(&live, &["--dry-run"]);
        assert_eq!(said["to"]["vaultFor"], "shared", "{shared}: {said:#}");
        assert_eq!(
            said["to"]["vault"],
            path(&live, "Documents/Mesa-work").as_str()
        );
        let (_, text, _) = live.run(&[&MOVE[..], &["--dry-run"]].concat(), "", &[]);
        assert!(
            text.contains("work uses the vault of default now"),
            "{text}"
        );

        let (_, message) = refused(&live, &[&MOVE[..], &["--yes"]].concat(), &[]);
        assert!(
            message.contains("work shares the vault of default"),
            "{message}"
        );
        for bad in ["vault", "linked/raw"] {
            let bad = path(&live, bad);
            let (_, message) = refused(
                &live,
                &[&MOVE[..], &["--yes", "--vault", &bad]].concat(),
                &[],
            );
            assert!(
                message.contains("each profile has a vault of its own"),
                "{message}"
            );
        }
        assert_eq!(profile(&live, "default", "vault"), before);
        assert_eq!(live.read(".mesa/work/config.yaml"), config);

        go(&live, &["--yes", "--vault", &path(&live, "work-vault")]);
        assert_eq!(profile(&live, "default", "vault"), before);
        assert!(live.read(".mesa/work/config.yaml").contains("work-vault"));
        assert!(live.home.join("work-vault/wiki/Lamp oil.md").exists());
        assert!(!live.home.join("work-vault/wiki/Boat list.md").exists());
    }
}

#[test]
fn a_profile_with_no_vault_gets_one_and_never_that_of_a_third() {
    let live = four_projects();
    target(&live, "gone");
    let config = live.read(".mesa/work/config.yaml");
    let third = config.replace(&path(&live, "gone"), &path(&live, "third-vault"));
    live.write(".mesa/third/config.yaml", &third);
    live.write("third-vault/log.md", "- of the third\n");
    // The usual place is taken by something else.
    live.write("Documents/Mesa-work/mine.txt", "x");
    let said = go(&live, &["--dry-run"]);
    assert_eq!(said["to"]["vaultFor"], "missing");
    assert_eq!(
        said["to"]["vault"],
        path(&live, "Documents/Mesa-work-2").as_str()
    );
    let (_, message) = refused(&live, &[&MOVE[..], &["--yes"]].concat(), &[]);
    assert!(message.contains("work has no vault"), "{message}");
    let bad = path(&live, "third-vault");
    let (_, message) = refused(
        &live,
        &[&MOVE[..], &["--yes", "--vault", &bad]].concat(),
        &[],
    );
    assert!(
        message.contains("is the vault of the profile third"),
        "{message}"
    );
    go(&live, &["--yes", "--vault", &path(&live, "work-vault")]);
    assert!(live.home.join("work-vault/wiki/Lamp oil.md").exists());
}

#[test]
fn the_whole_vault_is_copied_and_the_old_one_always_stays() {
    let live = four_projects();
    note(
        &live,
        "Personal/Ideas/Boat trip.md",
        None,
        "Mine. See [[Lamp oil]].",
    );
    live.write("vault/Personal/map.pdf", "not really a map");
    live.write(
        "vault/.obsidian/plugins/sync/data.json",
        "{\"token\": \"lanternsecretvalue\"}",
    );
    let index = live.read("vault/index.md");
    live.write(
        "vault/index.md",
        &format!("{index}\n## My own part\nA line with no link.\n"),
    );
    let vault = path(&live, "work-vault");
    let whole = ["--whole-vault", "--vault", &vault];
    let said = go(&live, &[&whole[..], &["--dry-run"]].concat());
    assert_eq!(said["wholeVault"], true);
    let goes = keys(&said, "goes");
    for key in [
        "vault:Personal/map.pdf",
        "vault:Personal/Ideas/Boat trip.md",
        "note:wiki/Both.md",
    ] {
        assert!(goes.contains(&key.to_owned()), "{goes:#?}");
    }
    // What is not in the vault is still the person's to decide.
    assert_eq!(keys(&said, "asks"), ["prompt:review", "session:c3c3c3c3"]);
    let before = tree(&live, "vault");
    let done = go(&live, &[&whole[..], &["--yes"]].concat());
    let copied = tree(&live, "work-vault");
    for (path, text) in &before {
        let own = ["AGENTS.md", "log.md", "index.md"].contains(&&**path);
        if path.starts_with(".obsidian") {
            assert!(!copied.contains_key(path), "{path}");
        } else if own {
            assert!(copied.contains_key(path), "{path}");
        } else {
            // The Receipts of the projects that move say so.
            let there = copied
                .get(path)
                .map(|t| t.replace("profile: work", "profile: default"));
            assert_eq!(there.as_ref(), Some(text), "{path}");
        }
    }
    for line in live.read("vault/index.md").lines() {
        assert!(copied["index.md"].lines().any(|l| l == line), "{line}");
    }
    assert!(!json!(copied).to_string().contains("lanternsecretvalue"));
    assert!(
        !live
            .read(".mesa/work/registry.yaml")
            .contains("quiet-harbor")
    );

    live.session("e5e5e5e5", json!({"endedAt": "2026-01-04T11:00:00.000Z"}));
    go(&live, &["--yes"]);
    let id = done["move"].as_str().unwrap();
    let ended = live.json(&["profile", "moves", "finish", id, "--yes", "--json"], &[]);
    assert_eq!(ended["data"]["stays"], json!([]), "{ended:#}");
    assert_eq!(tree(&live, "vault"), before);
    assert!(
        !live
            .read(".mesa/default/registry.yaml")
            .contains("lantern-cove")
    );
    assert_eq!(tree(&live, "work-vault"), copied);
}

#[test]
fn a_company_is_named_before_personal_notes_go_to_its_profile() {
    let live = four_projects();
    let dir = live.root.join("collected");
    std::fs::create_dir_all(&dir).unwrap();
    live.managed(json!({
        "org": {"id": "larkfield", "name": "Larkfield"},
        "audit": {"sink": {"dir": dir}, "profiles": ["work"], "mac": "LANTERN-07"},
    }));
    let said = |more: &[&str]| {
        live.run(&[&MOVE[..], &["--dry-run"], more].concat(), "", &[])
            .1
    };
    assert!(said(&["--whole-vault"]).contains("puts your personal notes in a work profile"));
    assert!(!said(&[]).contains("personal notes"));
}

#[test]
fn all_projects_are_chosen_at_once() {
    let live = four_projects();
    let all = [
        "profile",
        "move",
        "--all",
        "--to",
        "work",
        "--dry-run",
        "--json",
    ];
    let said = live.json(&all, &[])["data"].clone();
    assert_eq!(
        said["projects"],
        json!(["lantern-cove", "my-app", "quiet-harbor", "tide-mill"])
    );
    for args in [
        &["profile", "move", "my-app", "--all", "--to", "work"][..],
        &["profile", "move", "--to", "work"],
    ] {
        let (code, message) = refused(&live, args, &[]);
        assert!(code == "usage" && message.contains("--all"), "{message}");
    }
}

#[test]
fn no_later_yes_removes_from_a_vault_that_was_copied_whole() {
    let live = four_projects();
    let vault = path(&live, "work-vault");
    let first = go(&live, &["--yes", "--vault", &vault]);
    // A link is not followed, and what cannot be copied is said once.
    std::os::unix::fs::symlink(
        live.home.join("vault/log.md"),
        live.home.join("vault/wiki/Link.md"),
    )
    .unwrap();
    let before = tree(&live, "vault");
    let all = [
        "profile",
        "move",
        "--all",
        "--to",
        "work",
        "--whole-vault",
        "--yes",
        "--json",
    ];
    let second = live.json(&all, &[])["data"].clone();
    let stays = keys(&second, "stays");
    assert_eq!(
        stays.iter().filter(|k| k.ends_with("Link.md")).count(),
        1,
        "{stays:?}"
    );
    assert!(!live.home.join("work-vault/wiki/Link.md").exists());
    let id = first["move"].as_str().unwrap();
    live.json(&["profile", "moves", "finish", id, "--yes", "--json"], &[]);
    assert_eq!(tree(&live, "vault"), before);
}

#[test]
fn a_vault_shared_with_a_third_profile_takes_no_projects() {
    let live = four_projects();
    target(&live, "third-vault");
    let config = live.read(".mesa/work/config.yaml");
    live.write(".mesa/third/config.yaml", &config);
    live.write("third-vault/log.md", "- of both\n");
    let said = go(&live, &["--dry-run"]);
    assert_eq!(said["to"]["vaultFor"], "shared");
    assert_eq!(said["to"]["sharesWith"], "third");
    let (_, message) = refused(&live, &[&MOVE[..], &["--yes"]].concat(), &[]);
    assert!(
        message.contains("work shares the vault of third"),
        "{message}"
    );
}

#[test]
fn receipts_the_target_wrote_in_the_shared_vault_are_held() {
    let live = four_projects();
    target(&live, "vault");
    let dir = "vault/receipts/2026/01";
    let own = live.read(&format!(
        "{dir}/20260102T101500Z-action-01KDXB000000000000000000Q1.md"
    ));
    let own = own
        .replace("profile: default", "profile: work")
        .replace("0Q1", "0W1");
    live.write(
        &format!("{dir}/20260102T101500Z-action-01KDXB000000000000000000W1.md"),
        &own,
    );
    go(
        &live,
        &[
            "--yes",
            "--whole-vault",
            "--vault",
            &path(&live, "work-vault"),
        ],
    );
    let held = live.read(".mesa/work/audit/moved.json");
    assert!(held.contains("01KDXB000000000000000000W1"), "{held}");
    assert!(!held.contains("01KDXB000000000000000000Q1"), "{held}");
}
