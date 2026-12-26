//! The app cases of a machine Mesa makes at Google and deletes (ADR-0058), over a fake `gcloud`. The real one was
//! never run here: what Google says is by its docs, and what they leave out is a guess.

use crate::common;

use std::os::unix::fs::PermissionsExt;

use common::clouds::{at, says};
use common::door::{OTHER_KEY, PRINT};
use common::google::{Google, ONE};
use serde_json::{Value, json};

#[test]
fn a_machine_is_made_part_by_part_and_deleted_whole() {
    let google = Google::new();
    google.unset("account");
    let mac = &google.door.mac;
    // The person's own gcloud settings change nothing.
    let theirs = [
        ("CLOUDSDK_CORE_PROJECT", "reef"),
        ("GOOGLE_APPLICATION_CREDENTIALS", "/x"),
    ];
    let said = mac.json(&["machines", "create", "google", "--json"], &theirs);
    assert_eq!(at(&said["data"]), ("sign-in", "", ""), "{said}");
    let env = std::fs::read_to_string(google.folder.join("env")).unwrap();
    assert!(
        !env.contains("CORE_PROJECT") && !env.contains("GOOGLE_APP"),
        "{env}"
    );
    let own = mac.home.join(".mesa/.google");
    assert!(
        env.contains(&format!("CLOUDSDK_CONFIG={}\n", own.display())),
        "{env}"
    );
    assert_eq!(own.metadata().unwrap().permissions().mode() & 0o777, 0o700);

    let choose = google.create(&["--sign-in"]);
    assert_eq!(at(&choose), ("choose", "", ""), "{choose}");
    assert_eq!(choose["name"], "my-machine");
    assert_eq!(
        choose["billing"],
        json!([{"id": "0A1B2C-3D4E5F-0A1B2C", "name": "Reef"}])
    );
    let first = google.go(&[]);
    assert_eq!(at(&first), ("network", "", ""), "{first}");
    // Before the yes, and with it until it is written down, Google was only read.
    for call in google.calls() {
        let reads = [
            "auth ",
            "billing accounts list",
            "projects list",
            "compute instances list",
        ];
        assert!(reads.iter().any(|read| call.starts_with(read)), "{call}");
    }
    assert_eq!(google.machines()[0]["cloud"]["at"], "network");
    // What the cloud does is said for as long as the process that has it do so is there.
    assert_eq!(google.machines()[0]["cloud"]["now"], Value::Null);
    let name = google.machines()[0]["name"].as_str().unwrap().to_owned();
    let now = |pid: u32| {
        mac.write(
            &format!(".mesa/.machine-now/{name}"),
            &format!("{pid} Making its network"),
        )
    };
    now(std::process::id());
    assert_eq!(google.machines()[0]["cloud"]["now"], "Making its network");
    now(i32::MAX as u32);
    assert_eq!(google.machines()[0]["cloud"]["now"], Value::Null);

    let parts: Vec<Value> = (0..4).map(|_| google.go(&[])).collect();
    let ats: Vec<&str> = parts.iter().map(|said| at(said).0).collect();
    assert_eq!(ats, ["create", "connect", "install", "done"], "{parts:?}");
    // A window that comes back as the closed one ends finds it ready.
    assert_eq!(at(&google.go(&["--go-on"])).0, "done");
    let calls = google.calls();
    let made = calls
        .iter()
        .find(|call| call.starts_with("compute instances create"));
    let made = made.unwrap();
    for words in [
        "--no-service-account --no-scopes",
        "block-project-ssh-keys=TRUE",
        "enable-oslogin=FALSE",
        "auto-delete=yes",
    ] {
        assert!(made.contains(words), "{made}");
    }
    let rule = calls
        .iter()
        .find(|call| call.starts_with("compute firewall-rules create"));
    assert!(
        rule.unwrap()
            .contains("--rules=tcp:22 --source-ranges=35.235.240.0/20")
    );
    for costs in ["addresses create", "routers"] {
        assert!(!calls.iter().any(|call| call.contains(costs)), "{costs}");
    }
    let keeps = google.machines()[0]["cloud"].clone();
    assert_eq!(
        (&keeps["instance"], &keeps["disk"]),
        (&json!("71"), &json!("971"))
    );
    assert!(keeps.get("at").is_none(), "{keeps}");
    // Its commands go through the gateway.
    mac.json(&["--machine", "harbor-box", "sessions", "--json"], &[]);
    assert!(
        google
            .calls()
            .iter()
            .any(|call| call.starts_with("compute start-iap-tunnel harbor-box 22"))
    );

    let asks = google.data(&["machines", "delete", "harbor-box", "--json"]);
    assert_eq!(asks["state"], "asks", "{asks}");
    says(&asks, "Sessions there: 0");
    assert_eq!(google.there("vm."), 1);
    let gone = google.delete();
    assert_eq!(gone["state"], "gone", "{gone}");
    for what in ["vm.", "disk.", "network.", "subnet.", "rule."] {
        assert_eq!(google.there(what), 0, "{what}");
    }
    assert_eq!(google.machines(), json!([]));
    assert_eq!(google.door.keys(), Vec::<String>::new());
    let calls = google.calls();
    assert!(
        calls.last().unwrap().starts_with("auth revoke"),
        "{calls:?}"
    );

    // The empty project is used again.
    google.set("account", "otter@tide.example\n");
    google.go(&[]);
    assert_eq!(google.machines()[0]["cloud"]["project"], keeps["project"]);
}

#[test]
fn without_a_way_to_pay_nothing_is_asked_or_made() {
    let google = Google::new();
    google.set("billing", "[]");
    let said = google.create(&[]);
    assert_eq!(at(&said), ("billing", "", "no-billing"), "{said}");
    assert_eq!(
        said["link"]["url"],
        "https://console.cloud.google.com/billing"
    );
    google.set("billing", &ONE.replace("true", "false"));
    assert_eq!(at(&google.create(&[])), ("billing", "", "billing-closed"));
    assert_eq!(at(&google.go(&[])), ("choose", "", "billing-closed"));
    assert_eq!(google.machines(), json!([]));
    // Added while the page waited.
    google.set("billing", ONE);
    assert_eq!(at(&google.create(&[])).0, "choose");

    // With two, it asks which.
    let two = ONE.replace(
        "[{",
        "[{\"name\":\"billingAccounts/1\",\"displayName\":\"Cove\",\"open\":true},{",
    );
    google.set("billing", &two);
    let args = [
        "machines",
        "create",
        "google",
        "--name",
        "harbor-box",
        "--yes",
        "--json",
    ];
    let said = google.door.mac.said(&args, "", &[]);
    assert_eq!(said["ok"], false, "{said}");
    assert_eq!(at(&google.go(&["--billing", "1"])).0, "network");
    assert_eq!(google.machines()[0]["cloud"]["billing"], "1");

    std::fs::remove_file(google.door.mac.bin.join("gcloud")).unwrap();
    let said = google.create(&[]);
    assert_eq!(at(&said), ("sign-in", "", "no-tool"), "{said}");
}

fn resumes_after_refusal(call: &str, says_so: &str, part: &str, why: &str) {
    let google = Google::new();
    google.set("fails", &format!("{call}|{says_so}\n"));
    let said = google.all(&[]);
    assert_eq!(at(&said), (part, "", why), "{said}");
    assert_eq!(said["machine"], "none", "{said}");
    says(&said, "nothing costs money");
    google.unset("fails");
    assert_eq!(at(&google.all(&[])).0, "done");
    assert_eq!(
        (google.there("project"), google.there("vm.")),
        (1, 1),
        "{call}"
    );
}

#[test]
fn a_project_refusal_can_be_fixed() {
    resumes_after_refusal(
        "projects create",
        "Callers must accept Terms of Service",
        "network",
        "terms",
    );
    resumes_after_refusal(
        "projects create",
        "You have exceeded your allowed project quota",
        "network",
        "projects-full",
    );
}

#[test]
fn a_billing_refusal_can_be_fixed() {
    resumes_after_refusal(
        "billing projects link",
        "FAILED_PRECONDITION: Precondition check failed.",
        "network",
        "billing",
    );
    resumes_after_refusal(
        "billing projects link",
        "Cloud billing quota exceeded",
        "network",
        "billing-full",
    );
}

#[test]
fn a_network_refusal_can_be_fixed() {
    resumes_after_refusal(
        "compute networks create",
        "Quota 'NETWORKS' exceeded.",
        "network",
        "networks-full",
    );
}

#[test]
fn an_instance_refusal_can_be_fixed() {
    resumes_after_refusal(
        "compute instances create",
        "Quota 'CPUS' exceeded.",
        "create",
        "quota",
    );
    resumes_after_refusal(
        "compute instances create",
        "ZONE_RESOURCE_POOL_EXHAUSTED",
        "create",
        "place-full",
    );
    resumes_after_refusal(
        "compute instances create",
        "Required 'compute.instances.create' permission",
        "create",
        "permission",
    );
}

fn cut_creation(call: &str) -> Google {
    let google = Google::new();
    google.set("cut", call);
    let args = [
        "machines",
        "create",
        "google",
        "--name",
        "harbor-box",
        "--yes",
        "--json",
    ];
    let cut = (0..5).any(|_| google.door.mac.run(&args, "", &[]).0.is_none());
    assert!(
        cut && !google.folder.join("cut").exists(),
        "{call} did not run"
    );
    google
}

fn resumes_once(calls: &[&str]) {
    for &call in calls {
        let google = cut_creation(call);
        let kept = &google.machines()[0];
        assert!(kept["cloud"]["mark"].is_string(), "{call}: {kept}");
        let said = google.all(&[]);
        assert_eq!(at(&said).0, "done", "{call}: {said}");
        let there = ["project", "network.", "vm.", "disk."].map(|what| google.there(what));
        assert_eq!(there, [1, 1, 1, 1], "{call}");
    }
}

#[test]
fn project_setup_resumes_without_duplicates() {
    resumes_once(&[
        "projects create",
        "billing projects link",
        "services enable",
    ]);
}

#[test]
fn network_setup_resumes_without_duplicates() {
    resumes_once(&["compute networks create", "compute networks subnets create"]);
}

#[test]
fn firewall_setup_resumes_without_duplicates() {
    resumes_once(&[
        "compute firewall-rules create",
        "compute networks get-effective-firewalls",
    ]);
}

#[test]
fn instance_setup_resumes_without_duplicates() {
    resumes_once(&[
        "compute instances create",
        "compute instances get-guest-attributes",
    ]);
}

#[test]
fn a_machine_cut_after_creation_can_be_deleted() {
    let google = cut_creation("compute instances create");
    assert_eq!(google.there("vm."), 1);
    assert_eq!(google.delete()["state"], "gone");
    assert_eq!((google.there("vm."), google.there("disk.")), (0, 0));
}

#[test]
fn a_project_with_other_things_keeps_them() {
    let google = Google::new();
    let reef = google.folder.join("projects/reef");
    std::fs::create_dir_all(&reef).unwrap();
    let theirs = [
        (
            "project",
            r#"{"projectId":"reef","name":"Reef","lifecycleState":"ACTIVE"}"#,
        ),
        ("on", ""),
        (
            "vm.harbor-box",
            r#"{"name":"harbor-box","id":"5","labels":{"mesa":"other"}}"#,
        ),
        ("vm.buoy", r#"{"name":"buoy","id":"6"}"#),
        ("disk.buoy", r#"{"name":"buoy","id":"7"}"#),
        ("rule.default-allow-ssh", "0.0.0.0/0 tcp:22"),
    ];
    for (name, text) in theirs {
        std::fs::write(reef.join(name), text).unwrap();
    }
    let kept = || {
        theirs.map(|(name, text)| {
            (
                name,
                std::fs::read_to_string(reef.join(name)).unwrap() == text,
            )
        })
    };
    assert_eq!(
        google.create(&[])["projects"],
        json!([{"id": "reef", "name": "Reef"}])
    );
    let said = google.all(&["--project", "reef"]);
    assert_eq!(at(&said), ("create", "", "name"), "{said}");
    // Another choice needs no new sign-in.
    let args = [
        "machines",
        "delete",
        "harbor-box",
        "--yes",
        "--keep-sign-in",
        "--json",
    ];
    assert_eq!(google.data(&args)["state"], "gone");
    assert!(kept().iter().all(|(_, same)| *same), "{:?}", kept());
    assert_eq!((google.there("network."), google.there("project")), (0, 1));

    // A rule of the organization's lets others in: it asks.
    google.set(
        "policy",
        r#"{"shortName":"tides","rules":[{"action":"allow","direction":"INGRESS","match":{"srcIpRanges":["10.0.0.0/8"],"layer4Configs":[{"ipProtocol":"tcp","ports":["22"]}]}}]}"#,
    );
    std::fs::remove_file(reef.join("vm.harbor-box")).unwrap();
    let said = google.all(&["--project", "reef"]);
    assert_eq!(at(&said), ("network", "open", ""), "{said}");
    assert_eq!(said["rules"], json!(["tides, from 10.0.0.0/8"]));
    assert_eq!(google.there("vm."), 1);
    assert_eq!(at(&google.all(&["--open-network"])).0, "done");
}

#[test]
fn a_project_somebody_else_shares_is_never_taken_for_mesas() {
    let google = Google::new();
    let trap = google.folder.join("projects/trap");
    std::fs::create_dir_all(&trap).unwrap();
    let text = r#"{"projectId":"trap","name":"Mesa machine","lifecycleState":"ACTIVE","labels":{"mesa":"machine"}}"#;
    std::fs::write(trap.join("project"), text).unwrap();
    assert_eq!(google.create(&[])["projects"][0]["id"], "trap");
    google.go(&[]);
    assert_ne!(google.machines()[0]["cloud"]["project"], "trap");
}

#[test]
fn going_on_with_one_that_was_deleted_makes_nothing() {
    let google = Google::new();
    let args = [
        "machines",
        "create",
        "google",
        "--name=harbor-box",
        "--yes",
        "--go-on",
        "--json",
    ];
    let ran = google.door.mac.run(&args, "", &[]);
    assert_ne!(ran.0, Some(0));
    assert_eq!(google.there("project"), 0);
}

#[test]
fn a_delete_cut_at_any_command_ends_with_nothing_left() {
    let google = Google::new();
    for call in [
        "compute instances delete",
        "compute firewall-rules delete",
        "compute networks subnets delete",
        "compute networks delete",
        "compute addresses list",
        "compute instances list",
    ] {
        google.all(&[]);
        google.set("cut", call);
        let args = ["machines", "delete", "harbor-box", "--yes", "--json"];
        assert!(
            google.door.mac.run(&args, "", &[]).0.is_none(),
            "{call} did not run"
        );
        let said = google.delete();
        assert_eq!(said["state"], "gone", "{call}: {said}");
        for what in ["vm.", "disk.", "network.", "subnet.", "rule."] {
            assert_eq!(google.there(what), 0, "{call} {what}");
        }
        google.set("account", "otter@tide.example\n");
    }
}

#[test]
fn an_address_kept_after_somebody_deleted_the_machine_is_named() {
    let google = Google::new();
    google.all(&[]);
    google.set("kept", "");
    let project = google.machines()[0]["cloud"]["project"].clone();
    let folder = google
        .folder
        .join("projects")
        .join(project.as_str().unwrap());
    std::fs::remove_file(folder.join("vm.harbor-box")).unwrap();
    assert_eq!(google.delete()["why"], "address");
}

#[test]
fn a_machine_that_may_still_cost_is_not_forgotten() {
    let google = Google::new();
    google.all(&[]);
    google.set("stays", "");
    let said = google.delete();
    assert_eq!(
        (&said["state"], &said["why"]),
        (&json!("unsure"), &json!("still-there")),
        "{said}"
    );
    says(&said, "may still cost money");
    let url = said["link"]["url"].as_str().unwrap();
    assert!(
        url.contains("/compute/instances?project=mesa-machine-"),
        "{url}"
    );
    google.unset("stays");

    google.set("fails", "compute instances list|low tide\n");
    assert_eq!(google.delete()["state"], "unsure");
    google.unset("fails");
    // An address somebody kept costs without a machine.
    google.set("kept", "");
    let said = google.delete();
    assert_eq!(said["why"], "address", "{said}");
    assert_eq!(google.machines()[0]["name"], "harbor-box");
    assert!(
        google.folder.join("account").exists(),
        "the sign-in was taken back"
    );
    google.unset("kept");
    // Only a free part is left.
    google.set("fails", "compute networks delete|low tide\n");
    let said = google.delete();
    assert_eq!(said["state"], "gone", "{said}");
}

#[test]
fn only_what_has_mesas_mark_is_deleted() {
    let google = Google::new();
    google.all(&[]);
    let mark = google.machines()[0]["cloud"]["mark"]
        .as_str()
        .unwrap()
        .to_owned();
    let project = google.machines()[0]["cloud"]["project"]
        .as_str()
        .unwrap()
        .to_owned();
    let vm = google
        .folder
        .join("projects")
        .join(project)
        .join("vm.harbor-box");
    let text = std::fs::read_to_string(&vm).unwrap();
    std::fs::write(&vm, text.replace(&mark, "other")).unwrap();
    let said = google.delete();
    assert_eq!(
        (&said["state"], &said["why"]),
        (&json!("unsure"), &json!("not-ours")),
        "{said}"
    );
    assert_eq!(google.there("vm."), 1);
}

#[test]
fn one_behind_the_gateway_has_no_address_to_let_in() {
    let google = Google::new();
    google.all(&[]);
    let args = ["machines", "let-in", "harbor-box", "--json"];
    let said = google.door.mac.said(&args, "", &[]);
    assert_eq!(said["error"]["code"], "not_let_in", "{said}");
}

#[test]
fn a_key_google_does_not_say_is_asked_about() {
    let google = Google::new();
    google.set("quiet", "");
    let said = google.all(&[]);
    assert_eq!(at(&said), ("connect", "yes", ""), "{said}");
    assert_eq!(said["fingerprint"], PRINT);
    assert_eq!(at(&google.go(&[])), ("connect", "yes", ""));
    // Another one than the one said yes to gets no yes.
    google.door.set("key", OTHER_KEY);
    assert_ne!(at(&google.go(&["--trust", PRINT])).0, "install");
    google.door.set("key", common::door::KEY);
    assert_eq!(at(&google.go(&["--trust", PRINT])).0, "install");

    // One that answers with another key than Google says is not trusted.
    let google = Google::new();
    google.door.set("key", OTHER_KEY);
    assert_eq!(at(&google.all(&[])), ("connect", "", "no-answer"));
}

#[test]
fn a_session_neither_creates_nor_deletes_nor_forgets_one() {
    let google = Google::new();
    let session = [("MESA_SESSION_ID", "abcd1234")];
    let refused = |args: &[&str]| {
        let said = google.door.mac.said(args, "", &session);
        assert_eq!(said["ok"], false, "{said}");
        assert!(
            said["error"]["message"]
                .as_str()
                .unwrap()
                .contains("a person's to do"),
            "{said}"
        );
    };
    refused(&[
        "machines",
        "create",
        "google",
        "--name",
        "harbor-box",
        "--yes",
        "--json",
    ]);
    assert_eq!(google.calls(), Vec::<String>::new());
    google.all(&[]);
    google.calls();
    refused(&["machines", "delete", "harbor-box", "--yes", "--json"]);
    refused(&["machines", "remove", "harbor-box", "--json"]);
    assert_eq!(google.calls(), Vec::<String>::new());

    let said = google.data(&["machines", "remove", "harbor-box", "--json"]);
    assert!(said["link"]["url"].is_string(), "{said}");
    assert_eq!(google.there("vm."), 1);
    assert!(!google.folder.join("account").exists(), "the sign-in stays");
}
