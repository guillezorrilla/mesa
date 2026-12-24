//! The app cases of connecting a machine (ADR-0055): `mesa machines connect`, over a fake `ssh` that keeps
//! OpenSSH's own rules of keys and sign-ins.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use common::door::{Door, KEY, OTHER_KEY, PASSWORD, PRINT, TO};
use common::holding;
use serde_json::{Value, json};

const SSH_FILES: [&str; 2] = [".ssh/config", ".ssh/known_hosts"];

fn at(said: &Value) -> (&str, &str, &str) {
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    (text("at"), text("needs"), text("why"))
}

fn nothing(door: &Door) {
    assert_eq!(door.keys(), Vec::<String>::new());
    let list = door.mac.json(&["machines", "--json"], &[]);
    assert_eq!(list["data"]["machines"], json!([]));
    assert!(
        !door.mac.home.join("keychain").exists(),
        "a passphrase was kept"
    );
}

#[test]
fn a_computer_with_a_password_becomes_a_machine() {
    let door = Door::new();
    let before = SSH_FILES.map(|file| door.mac.read(file));
    let first = door.connect(&[], "");
    assert_eq!(at(&first), ("trust", "yes", ""), "{first}");
    assert_eq!(first["fingerprint"], PRINT);
    let asks = door.connect(&["--trust", PRINT], "");
    assert_eq!(at(&asks), ("sign-in", "password", ""), "{asks}");
    nothing(&door);

    let wrong = door.sign_in("high tide");
    assert_eq!(at(&wrong), ("sign-in", "password", "wrong-password"));
    assert!(
        door.mac
            .home
            .join(".mesa/.machine-keys")
            .read_dir()
            .unwrap()
            .next()
            .is_none()
    );

    let installs = door.sign_in(PASSWORD);
    assert_eq!(at(&installs), ("install", "install", ""), "{installs}");
    let command = installs["command"].as_str().unwrap();
    assert!(command.contains("sudo loginctl enable-linger"), "{command}");
    assert!(command.contains("/install.sh | sh"), "{command}");
    // What the machine itself asked got no answer.
    assert_eq!(door.mac.read("door.leak"), "");

    // A download that is cut off goes on with the next try, and nobody signs in again.
    door.there.write("cut", "");
    assert_ne!(door.install(), Some(0));
    let again = door.connect(&[], "");
    assert_eq!(at(&again), ("install", "install", ""), "{again}");
    std::fs::remove_file(door.there.home.join("cut")).unwrap();
    assert_eq!(door.install(), Some(0));
    let done = door.connect(&[], "");
    assert_eq!(at(&done), ("done", "", ""), "{done}");
    assert_eq!((&done["name"], &done["to"]), (&json!("tide"), &json!(TO)));
    assert_eq!(
        door.authorized().lines().count(),
        1,
        "{}",
        door.authorized()
    );

    let list = door.mac.json(&["machines", "--json"], &[]);
    let tide = json!([{"name": "tide", "address": TO, "profile": "default"}]);
    assert_eq!(list["data"]["machines"], tide);
    let folder = door.mac.home.join(".mesa/.machine-keys").join(TO);
    let mode = |path: PathBuf| path.metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(
        (mode(folder.clone()), mode(folder.join("key"))),
        (0o700, 0o600)
    );
    for home in [&door.mac.home, &door.there.home] {
        std::fs::remove_file(door.mac.home.join("door.password")).unwrap_or_default();
        assert_eq!(holding(home, PASSWORD), Vec::<PathBuf>::new());
    }
    let passphrase = door.mac.read(&format!("keychain/mesa.machine-key.{TO}"));
    assert_eq!(holding(&door.mac.home, &passphrase).len(), 1);

    // Its vault crosses by git with the same key.
    door.mac.json(
        &["machines", "vault", "send", "tide", "--yes", "--json"],
        &[],
    );
    let services = common::systemd::units(&door.there, "enabled");
    assert!(
        !services.is_empty(),
        "nothing brings work back after a restart"
    );

    let removed = door
        .mac
        .json(&["machines", "remove", "tide", "--json"], &[]);
    assert!(removed["data"].get("keyLeft").is_none(), "{removed}");
    assert_eq!(door.authorized(), "");
    assert_eq!(door.keys(), Vec::<String>::new());
    assert_eq!(
        door.mac.home.join("keychain").read_dir().unwrap().count(),
        0
    );
    assert_eq!(SSH_FILES.map(|file| door.mac.read(file)), before);
}

#[test]
fn a_computer_whose_key_changed_gets_no_password() {
    // Between the yes and the password.
    let door = Door::new();
    door.set("key", OTHER_KEY);
    let said = door.sign_in(PASSWORD);
    assert_eq!(at(&said), ("trust", "", "changed"), "{said}");
    assert!(
        !door.mac.home.join("door.asked").exists(),
        "the password was sent"
    );
    nothing(&door);

    // Since the person's own SSH knew it.
    let door = Door::new();
    let known = format!("tide.example {OTHER_KEY}\n");
    door.mac.write(".ssh/known_hosts", &known);
    for said in [door.connect(&[], ""), door.sign_in(PASSWORD)] {
        assert_eq!(at(&said), ("trust", "", "changed"), "{said}");
        assert!(
            said["message"].as_str().unwrap().contains("ssh-keygen -R"),
            "{said}"
        );
    }
    assert!(
        !door.mac.home.join("door.asked").exists(),
        "the password was sent"
    );
    nothing(&door);
    assert_eq!(door.mac.read(".ssh/known_hosts"), known);

    // Since it was connected.
    door.mac.write(".ssh/known_hosts", "");
    door.sign_in(PASSWORD);
    door.set("key", OTHER_KEY);
    let said = door.connect(&[], "");
    assert_eq!(at(&said), ("trust", "", "changed"), "{said}");
}

#[test]
fn a_computer_this_macs_own_ssh_opens_needs_no_password() {
    let door = Door::new();
    door.set("theirs", "");
    door.set("ways", "publickey");
    door.mac
        .write(".ssh/known_hosts", &format!("tide.example {KEY}\n"));
    let said = door.connect(&[], "");
    assert_eq!(at(&said), ("install", "install", ""), "{said}");
    // It goes on with the key made for it, without theirs.
    std::fs::remove_file(door.mac.home.join("door.theirs")).unwrap();
    assert_eq!(door.install(), Some(0));
    assert_eq!(at(&door.connect(&[], "")).0, "done");
}

#[test]
fn what_is_in_the_way_is_said_with_its_cause() {
    let door = Door::new();
    for (mode, why, words) in [
        (
            "silent",
            "no-answer",
            "does its firewall let this Mac in on port 22?",
        ),
        ("refused", "refused", "refuses the connection"),
    ] {
        door.set("mode", mode);
        let said = door.connect(&[], "");
        assert_eq!(at(&said), ("reach", "", why), "{said}");
        assert!(said["message"].as_str().unwrap().contains(words), "{said}");
    }
    door.set("mode", "");
    door.set("ways", "publickey");
    let said = door.connect(&["--trust", PRINT], "");
    assert_eq!(at(&said), ("sign-in", "", "no-password"), "{said}");
    nothing(&door);

    door.set("ways", "publickey,password");
    for (system, free, why) in [
        ("debian 12", 80_000_000, "not-ubuntu"),
        ("ubuntu 20.04", 80_000_000, "too-old"),
        ("ubuntu 22.04", 400_000, "no-room"),
    ] {
        door.system(system, free);
        let said = door.sign_in(PASSWORD);
        assert_eq!(at(&said), ("install", "", why), "{said}");
    }
    // The connection that asks what runs there is the one that drops.
    door.set("system", "");
    let said = door.sign_in(PASSWORD);
    assert_eq!(at(&said), ("reach", "", "no-answer"), "{said}");
    for bad in [
        "203.0.113.10",
        "-oProxyCommand=x",
        "tide@",
        "ssh -J gate tide@tide",
    ] {
        let said = door
            .mac
            .said(&["machines", "connect", "--json", "--", bad], "", &[]);
        assert_eq!(said["error"]["code"], "usage", "{bad}: {said}");
    }
}

#[test]
fn a_try_that_was_cut_off_goes_on_with_the_same_key() {
    let door = Door::new();
    door.set("mode", "cut");
    let said = door.sign_in(PASSWORD);
    assert_eq!(at(&said).0, "reach", "{said}");
    let line = door.authorized();
    assert_eq!(line.lines().count(), 1, "{line}");
    // It is on the list already, so what is kept of it can be removed.
    let list = door.mac.json(&["machines", "--json"], &[]);
    assert_eq!(list["data"]["machines"][0]["name"], "tide", "{list}");
    door.set("mode", "");
    // No password this time: the key that was left there lets it in.
    let said = door.connect(&[], "");
    assert_eq!(at(&said), ("install", "install", ""), "{said}");
    assert_eq!(door.authorized(), line);
    // Taken out by hand there, the same key is put back.
    door.there.write(".ssh/authorized_keys", "");
    assert_eq!(at(&door.connect(&[], "")), ("sign-in", "password", ""));
    door.sign_in(PASSWORD);
    assert_eq!(door.authorized(), line);

    door.set("mode", "silent");
    let removed = door
        .mac
        .json(&["machines", "remove", "tide", "--json"], &[]);
    assert_eq!(removed["data"]["keyLeft"], true, "{removed}");
    assert_eq!(door.keys(), Vec::<String>::new());
}

#[test]
fn a_name_of_the_ssh_config_connects_without_a_question() {
    let door = Door::new();
    let connect = [
        "machines",
        "connect",
        "ssh tide-pool",
        "--name",
        "tide",
        "--json",
    ];
    let said = door.mac.json(&connect, &[])["data"].clone();
    assert_eq!(at(&said), ("install", "install", ""), "{said}");
    assert_eq!(door.install(), Some(0));
    let said = door.mac.json(&connect, &[])["data"].clone();
    assert_eq!(at(&said), ("done", "", ""), "{said}");
    assert_eq!(door.keys(), Vec::<String>::new());
    let log = door.mac.read("ssh.log");
    assert!(
        !log.contains("-F ") && !log.contains("IdentityFile"),
        "{log}"
    );
    let in_a_session = [("MESA_SESSION_ID", "ab12cd34")];
    let refused = door.mac.said(&connect, "", &in_a_session);
    assert_eq!(refused["error"]["code"], "usage", "{refused}");
}

#[test]
fn a_key_that_cannot_be_put_there_is_not_a_wrong_password() {
    let door = Door::new();
    door.there
        .write(".ssh", "a file where the folder should be");
    let said = door.sign_in(PASSWORD);
    assert_eq!(at(&said), ("sign-in", "", "stopped"), "{said}");
    // The password's own words are not in the way when the machine says these.
    door.there
        .tool("touch", "echo 'touch: Permission denied' >&2; exit 1\n");
    std::fs::remove_file(door.there.home.join(".ssh")).unwrap();
    let said = door.sign_in(PASSWORD);
    assert_eq!(at(&said), ("sign-in", "", "stopped"), "{said}");
}

#[test]
fn a_key_known_of_the_host_holds_on_another_port_of_it() {
    let door = Door::new();
    door.set("theirs", "");
    let known = format!("tide.example {KEY}\n");
    door.mac.write(".ssh/known_hosts", &known);
    let to = "tide@tide.example:2222";
    let said = door.mac.json(&["machines", "connect", to, "--json"], &[]);
    assert_eq!(at(&said["data"]), ("install", "install", ""), "{said}");
    assert_eq!(door.mac.read(".ssh/known_hosts"), known);
}
