//! `mesa update install` on Linux, from a feed and a file of the case's own (fixtures/update: a script
//! that says it is 99.0.0, signed as that version and as 98.0.0 with a key made for this test).

use crate::common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::systemd::linux;
use common::{Live, http, message};
use serde_json::{Value, json};

const FILE: &[u8] = include_bytes!("fixtures/update/mesa.gz");
const SIGNED: &str = include_str!("fixtures/update/99.0.0.sig");
const SIGNED_OLDER: &str = include_str!("fixtures/update/98.0.0.sig");
const KEY: &str = include_str!("fixtures/update/key.pub");

struct Offer {
    version: &'static str,
    signature: &'static str,
    file: Vec<u8>,
    key: &'static str,
}

const GOOD: fn() -> Offer = || Offer {
    version: "99.0.0",
    signature: SIGNED,
    file: FILE.to_vec(),
    key: KEY,
};

/// A machine with this mesa in the person's own folder, where the update replaces it.
fn machine() -> (Live, PathBuf) {
    let live = linux();
    let folder = live.home.join(".local/bin");
    std::fs::create_dir_all(&folder).unwrap();
    let mesa = folder.join("mesa");
    // By a program of its own: Linux runs no file that a child another case starts holds open.
    let copied = Command::new("cp")
        .arg(env!("CARGO_BIN_EXE_mesa"))
        .arg(&mesa)
        .status();
    assert!(copied.unwrap().success());
    (live, mesa)
}

/// What `update install` said when the feed had `offer`.
fn install(live: &Live, mesa: &Path, offer: Offer) -> Value {
    let arch = std::env::consts::ARCH;
    let url = "https://github.com/tide/mesa.gz";
    let feed = json!({"version": offer.version, "platforms": {
        format!("linux-{arch}"): {"url": url, "signature": offer.signature}}});
    let base = http::serve(live, move |request| {
        let path = request.line.split(' ').nth(1)?.to_owned();
        let moved = "Location: /moved\r\n".to_owned();
        Some(match path.as_str() {
            path if path.ends_with("/latest.json") => {
                (200, String::new(), feed.to_string().into_bytes())
            }
            // GitHub answers a release's file with its address elsewhere.
            "/github.com/tide/mesa.gz" => (302, moved, Vec::new()),
            "/moved" => (200, String::new(), offer.file.clone()),
            _ => (404, String::new(), Vec::new()),
        })
    });
    let ran = Command::new(mesa)
        .args(["update", "install", "--json"])
        .current_dir(&live.cwd)
        .env_clear()
        .envs(live.env())
        .env("MESA_TEST_BASE_URL", base)
        .env("MESA_TEST_UPDATE_KEY", offer.key)
        .output()
        .unwrap();
    let out = String::from_utf8(ran.stdout).unwrap();
    serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}{:?}", ran.stderr))
}

/// The person's folder has the mesa it had and nothing else.
fn untouched(mesa: &Path) {
    let names = std::fs::read_dir(mesa.parent().unwrap()).unwrap();
    let names: Vec<_> = names.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names, ["mesa"]);
    let size = |path: &Path| std::fs::metadata(path).unwrap().len();
    assert_eq!(size(mesa), size(env!("CARGO_BIN_EXE_mesa").as_ref()));
}

#[test]
fn a_signed_release_takes_the_binarys_place_and_the_listeners_start_on_it() {
    let (live, mesa) = machine();
    for unit in [
        "phone.default.service",
        "phone.work.service",
        "automations.default.service",
    ] {
        live.write(&format!(".config/systemd/user/com.mesa.{unit}"), "");
    }
    let said = install(&live, &mesa, GOOD());
    assert_eq!(said["data"]["outcome"], "installed", "{said}");
    let now = Command::new(&mesa).output().unwrap().stdout;
    assert_eq!(String::from_utf8(now).unwrap(), "99.0.0\n");
    let mode = std::fs::metadata(&mesa).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111);
    let left = std::fs::read_dir(mesa.parent().unwrap()).unwrap().count();
    assert_eq!(left, 1);
    let asked = live.read("systemctl.log");
    let restarted = asked
        .lines()
        .find(|line| line.contains("try-restart"))
        .unwrap();
    assert!(
        restarted.contains("phone.default") && restarted.contains("phone.work"),
        "{asked}"
    );
    assert!(!restarted.contains("automations"), "{asked}");
}

#[test]
fn what_is_not_the_signed_release_leaves_the_binary_as_it_was() {
    let app: Value = serde_json::from_str(include_str!(
        "../../../apps/desktop/src-tauri/tauri.conf.json"
    ))
    .unwrap();
    let theirs = app["plugins"]["updater"]["pubkey"].as_str().unwrap();
    let theirs: &'static str = theirs.to_owned().leak();
    let offers = [
        (
            Offer {
                key: theirs,
                ..GOOD()
            },
            "not Mesa's",
        ),
        (
            Offer {
                file: [FILE, b"\n"].concat(),
                ..GOOD()
            },
            "not Mesa's",
        ),
        (
            Offer {
                signature: "",
                ..GOOD()
            },
            "no signature",
        ),
        (
            Offer {
                signature: SIGNED_OLDER,
                ..GOOD()
            },
            "signed as version 98.0.0",
        ),
        // Signed as 98.0.0 and offered so, but it says it is another.
        (
            Offer {
                signature: SIGNED_OLDER,
                version: "98.0.0",
                ..GOOD()
            },
            "does not run on this",
        ),
    ];
    for (offer, why) in offers {
        let (live, mesa) = machine();
        let said = install(&live, &mesa, offer);
        assert!(message(&said).contains(why), "{why}: {said}");
        assert!(message(&said).contains("is as it was"), "{said}");
        untouched(&mesa);
    }
}

#[test]
fn an_older_release_is_no_update() {
    let (live, mesa) = machine();
    let said = install(
        &live,
        &mesa,
        Offer {
            version: "0.0.1",
            ..GOOD()
        },
    );
    assert_eq!(said["data"]["outcome"], "up-to-date", "{said}");
    untouched(&mesa);
}

#[test]
fn a_folder_that_takes_no_file_says_so() {
    let (live, mesa) = machine();
    let folder = mesa.parent().unwrap();
    let mode = |mode| std::fs::set_permissions(folder, PermissionsExt::from_mode(mode)).unwrap();
    mode(0o555);
    let said = install(&live, &mesa, GOOD());
    mode(0o755);
    assert!(message(&said).contains("ermission denied"), "{said}");
    untouched(&mesa);
}
