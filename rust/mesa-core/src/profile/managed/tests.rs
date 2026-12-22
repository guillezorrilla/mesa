use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::*;

/// A managed folder of this test's own, gone with the value.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let id = crate::shared::state::uuid().unwrap();
        let folder = std::env::temp_dir().join(format!("mesa-managed-{id}"));
        std::fs::create_dir(&folder).unwrap();
        mode(&folder, 0o755);
        Folder(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("com.guillezorrilla.mesa.plist")
    }

    fn write(&self, bytes: &[u8]) {
        std::fs::write(self.file(), bytes).unwrap();
        mode(&self.file(), 0o644);
    }

    fn source(&self) -> Source {
        Source {
            path: self.file(),
            // SAFETY: geteuid takes nothing and cannot fail.
            owner: unsafe { libc::geteuid() },
        }
    }

    fn read(&self) -> Result<Option<Managed>, String> {
        read(&self.source()).map_err(|f| {
            assert_eq!(f.code, "managed_invalid");
            let why = f
                .message
                .strip_prefix("the managed config cannot be used: ");
            why.expect(&f.message).to_owned()
        })
    }

    fn why(&self) -> String {
        self.read().err().expect("a file that cannot be used")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mode(path: &std::path::Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn xml(inside: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>{inside}</dict></plist>"
    )
}

const LOCKED: &str = "<key>agents</key><dict><key>claude</key><dict><key>skipPermissions</key><false/></dict></dict>";

/// The settings of `tree`, or why they cannot be used.
fn sorted(tree: Value) -> Result<Managed, String> {
    keys::sorted(tree.as_object().unwrap().clone())
}

fn why(tree: Value) -> String {
    sorted(tree).err().expect("settings that cannot be used")
}

#[test]
fn no_file_is_no_managed_config() {
    assert!(Folder::new().read().unwrap().is_none());
    // Nor one in a folder that is not there.
    let source = Source {
        path: "/nowhere/at/all.plist".into(),
        owner: 0,
    };
    assert!(
        read(&source)
            .unwrap_or_else(|f| panic!("{}", f.message))
            .is_none()
    );
}

#[test]
fn a_text_and_a_binary_file_read_the_same() {
    let folder = Folder::new();
    folder.write(xml(&format!("<key>PayloadUUID</key><string>x</string>{LOCKED}")).as_bytes());
    let text = folder.read().unwrap().unwrap();
    let mut binary = Vec::new();
    let tree = plist::Value::from_reader(std::io::Cursor::new(xml(LOCKED))).unwrap();
    tree.to_writer_binary(&mut binary).unwrap();
    folder.write(&binary);
    let binary = folder.read().unwrap().unwrap();
    for managed in [text, binary] {
        assert_eq!(managed.names, ["agents.claude.skipPermissions"]);
        let value = managed.profile("agents.claude.skipPermissions");
        assert_eq!(value, Some(&json!(false)));
    }
}

#[test]
fn a_file_that_cannot_be_trusted_is_an_error() {
    let folder = Folder::new();
    let good = xml(LOCKED);
    folder.write(&good.as_bytes()[..good.len() / 2]);
    assert!(folder.why().contains("is not a property list"));
    folder.write(b"");
    assert!(folder.why().contains("is not a property list"));
    folder.write(b"<plist version=\"1.0\"><array/></plist>");
    assert!(folder.why().contains("is not a dictionary"));
    folder.write(&vec![b' '; 1024 * 1024 + 1]);
    assert!(folder.why().contains("is over"));

    folder.write(good.as_bytes());
    for open in [0o664, 0o646] {
        mode(&folder.file(), open);
        assert!(folder.why().contains("can be written by others"));
    }
    mode(&folder.file(), 0o000);
    // Root reads it whatever its mode.
    if folder.source().owner != 0 {
        assert!(folder.why().contains("cannot be opened"));
    }
    mode(&folder.file(), 0o644);
    mode(&folder.0, 0o775);
    assert!(folder.why().contains("can be written by others"));
    mode(&folder.0, 0o755);
    let other = Source {
        owner: folder.source().owner + 1,
        ..folder.source()
    };
    assert!(
        read(&other)
            .err()
            .unwrap()
            .message
            .contains("is owned by user")
    );

    let real = folder.0.join("real.plist");
    std::fs::rename(folder.file(), &real).unwrap();
    std::os::unix::fs::symlink(&real, folder.file()).unwrap();
    assert!(folder.why().contains("is a symlink"));
    std::fs::remove_file(folder.file()).unwrap();
    std::fs::create_dir(folder.file()).unwrap();
    assert!(folder.why().contains("is not a file"));
}

#[test]
fn a_date_is_no_setting() {
    let folder = Folder::new();
    folder.write(xml("<key>installs</key><date>2026-01-01T00:00:00Z</date>").as_bytes());
    assert_eq!(folder.why(), "installs is of a kind no setting takes");
}

#[test]
fn every_key_is_known_allowed_and_well_formed() {
    assert_eq!(why(json!({"vault": "/tmp/x"})), "vault may not be managed");
    assert_eq!(why(json!({"keys": {"a": "b"}})), "keys may not be managed");
    let slack = json!({"slack": {"workspace": "x"}});
    assert_eq!(why(slack), "slack.workspace may not be managed");
    for unknown in [
        json!({"slak": {"enabled": false}}),
        json!({"forges": {"enable": false}}),
        json!({"agents": {"claude": {"skipPermission": false}}}),
    ] {
        assert!(why(unknown).contains("is not a key this Mesa knows"));
    }
    assert_eq!(why(json!({"agents": true})), "agents must be a dictionary");
    // Neither the word for no nor a value of another kind turns a switch off quietly.
    for wrong in [json!("false"), json!(0), json!("no")] {
        assert!(why(json!({"installs": wrong})).starts_with("installs: "));
    }
    assert!(
        why(json!({"run": {"permissionMode": "sometimes"}})).starts_with("run.permissionMode: ")
    );
    let bucket = json!({"sharing": {"bucket": {"kind": "s3", "secretAccessKey": "k"}}});
    assert!(why(bucket).starts_with("sharing.bucket"));
    assert!(why(json!({"broker": {"url": "http://broker.example"}})).starts_with("broker.url: "));
}

#[test]
fn keys_that_need_another_say_so() {
    let oidc = |more: Value| {
        let mut sign_in = json!({"provider": "oidc", "issuer": "https://id.example"});
        sign_in
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"signIn": sign_in})
    };
    assert_eq!(
        why(oidc(json!({}))),
        "signIn.provider oidc needs signIn.clientId"
    );
    assert!(sorted(oidc(json!({"clientId": "mesa", "port": 8765}))).is_ok());
    let listed = oidc(json!({"clientId": "mesa", "companies": ["tide.example"]}));
    assert!(why(listed).starts_with("signIn.companies is for"));
    let sign_in = |sign_in: Value| why(json!({"signIn": sign_in}));
    assert_eq!(
        sign_in(json!({"required": true})),
        "signIn.required needs signIn.provider"
    );
    for preset in ["google", "microsoft"] {
        let said = sign_in(json!({"provider": preset}));
        assert_eq!(
            said,
            format!("signIn.provider {preset} needs signIn.companies")
        );
    }
    let google = json!({"provider": "google", "companies": ["tide.example"]});
    let with = |key: &str, value: &str| {
        let mut google = google.clone();
        google[key] = json!(value);
        sign_in(google)
    };
    assert_eq!(
        with("clientId", "mesa"),
        "signIn.clientId of Google needs signIn.clientSecret"
    );
    assert!(with("issuer", "https://id.example").starts_with("signIn.issuer is for"));
    assert!(sorted(json!({"signIn": google})).is_ok());
    let audience = json!({"sharing": {"audience": "company"}});
    assert_eq!(why(audience), "sharing.audience needs sharing.companyKeys");
}

#[test]
fn an_audit_sink_is_of_a_known_kind() {
    let sink =
        |sink: Value| json!({"audit": {"profiles": ["work"], "mac": "Tide 4", "sink": sink}});
    let to =
        |kind: &str| json!({"kind": kind, "url": "https://log.example/in", "tokenKey": "tide-log"});
    let bucket = json!({"kind": "s3", "endpoint": "https://s3.example", "bucket": "tide-log", "region": "eu-1", "prefix": "mesa/"});
    for good in [
        json!({"dir": "/Volumes/log"}),
        json!({"kind": "folder", "dir": "/Volumes/log"}),
        json!({"url": "https://log.example/in", "tokenKey": "tide-log"}),
        to("https"),
        to("splunk"),
        to("datadog"),
        bucket.clone(),
    ] {
        assert_eq!(sorted(sink(good)).err(), None);
    }
    let mut keyed = bucket;
    keyed["secretAccessKey"] = json!("k");
    for wrong in [
        to("folder"),
        to("syslog"),
        json!({"kind": "splunk", "dir": "/Volumes/log"}),
        json!({"url": "http://log.example", "tokenKey": "k"}),
        json!({"url": "https://log.example"}),
        keyed,
    ] {
        assert!(why(sink(wrong)).starts_with("audit.sink"));
    }
    let bare = json!({"audit": {"sink": {"dir": "/Volumes/log"}}});
    assert_eq!(why(bare), "audit.sink needs audit.profiles");
}

#[test]
fn what_turns_the_checks_off_does_not_stand_beside_a_no() {
    let codex = json!({"agents": {"codex": {"bypass": false, "sandbox": "danger-full-access"}}});
    assert!(why(codex).contains("danger-full-access"));
    let claude = json!({"agents": {"claude": {"skipPermissions": false}}, "run": {"permissionMode": "bypassPermissions"}});
    assert!(why(claude).contains("bypassPermissions"));
}

#[test]
fn a_secret_is_never_said() {
    let secret = "tide-secret";
    let sign_in = |more: Value| {
        let mut sign_in = json!({"clientSecret": secret});
        sign_in
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"signIn": sign_in})
    };
    for wrong in [
        sign_in(json!({})),
        sign_in(json!({"clientId": "mesa", "port": 80})),
        json!({"signIn": {"clientId": "mesa", "clientSecret": [secret]}}),
        json!({"signIn": {"clientId": "mesa", "clientSecret": {secret: secret}}}),
        json!({"signIn": {"clientId": "mesa", "clientSecret": secret.repeat(200)}}),
    ] {
        assert!(!why(wrong).contains(secret));
    }
    let managed =
        sorted(sign_in(json!({"clientId": "mesa"}))).unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(managed.only("signIn.clientSecret"), secret);
    assert!(!managed.seen().to_string().contains(secret));

    let folder = Folder::new();
    folder.write(xml(&format!("<key>signIn</key><string>{secret}</strin>")).as_bytes());
    assert!(!folder.why().contains(secret));
}

#[test]
fn managed_values_stand_over_the_profiles_and_managed_only_keys_do_not() {
    let managed = sorted(json!({
        "agents": {"claude": {"skipPermissions": false}},
        "slack": {"enabled": false},
    }));
    let managed = managed.unwrap_or_else(|why| panic!("{why}"));
    let own = json!({"agents": {"claude": {"skipPermissions": true}}, "slack": {"bot": "scout"}});
    let laid = managed.over(own);
    assert_eq!(laid["agents"]["claude"]["skipPermissions"], false);
    assert_eq!(laid["slack"], json!({"bot": "scout"}));
    assert_eq!(managed.only("slack.enabled"), false);
}

#[test]
fn an_override_the_company_manages_is_named() {
    let managed = sorted(json!({"defaultAgent": "claude", "worktrees": {"fetch": true}}));
    let managed = managed.unwrap_or_else(|why| panic!("{why}"));
    let project =
        json!({"name": "x", "agent": "codex", "worktrees": {"fetch": false, "base": "main"}});
    assert_eq!(
        overrides::of(&managed, &project),
        ["agent", "worktrees.fetch"]
    );
}
