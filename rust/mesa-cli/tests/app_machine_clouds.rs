//! The app cases of a machine Mesa makes at Amazon or Microsoft and deletes (ADR-0060), over a fake `aws` and `az`.
//! The real ones were never run here: what they say is by their docs, and what those leave out is a guess.

use crate::common;

use common::clouds::{At, REEF, at, says};
use common::door::PRINT;
use serde_json::{Value, json};

const BOTH: [&str; 2] = ["aws", "azure"];

/// The first words of the call that makes the machine.
fn makes(cloud: &str) -> &'static str {
    if cloud == "aws" {
        "ec2 run-instances"
    } else {
        "vm create"
    }
}

#[test]
fn a_machine_is_made_part_by_part_and_deleted_whole() {
    for cloud in BOTH {
        let there = At::new(cloud);
        there.unset("account");
        assert_eq!(at(&there.create(&[])), ("sign-in", "", ""));
        let choose = there.create(&["--sign-in"]);
        assert_eq!(at(&choose), ("choose", "", ""), "{choose}");
        assert_eq!(choose["name"], "my-machine");
        assert!(choose["places"].as_array().unwrap().len() > 5);
        assert_eq!(at(&there.go(&[])).0, "network");
        // Before the yes, and with it until it is written down, the cloud was only read.
        assert_eq!(there.made(), Vec::<String>::new());
        assert_eq!(*there.asked.lock().unwrap(), 0);
        assert_eq!(there.machines()[0]["cloud"]["id"], cloud);
        there.calls();

        let parts: Vec<Value> = (0..4).map(|_| there.go(&[])).collect();
        let ats: Vec<&str> = parts.iter().map(|said| at(said).0).collect();
        assert_eq!(ats, ["create", "connect", "install", "done"], "{parts:?}");
        assert_eq!(there.lets_in(), "198.51.100.7/32");
        let calls = there.calls();
        let first = |what: &str| {
            calls
                .iter()
                .position(|call| call.starts_with(what))
                .unwrap()
        };
        let closes = if cloud == "aws" {
            "ec2 authorize-security-group-ingress"
        } else {
            "network nsg rule create"
        };
        assert!(first(closes) < first(makes(cloud)), "{calls:?}");
        let made = &calls[first(makes(cloud))];
        let words: &[&str] = match cloud {
            "aws" => &[
                "HttpTokens=required",
                "CpuCredits=standard",
                "\"Encrypted\":true",
                "\"DeleteOnTermination\":true",
                "\"ssh_pwauth\":false",
                "\"disable_root\":true",
            ],
            _ => &[
                "--nsg-rule NONE",
                "--authentication-type ssh",
                "--os-disk-delete-option Delete",
            ],
        };
        for word in words {
            assert!(made.contains(word), "{word}: {made}");
        }
        assert!(!made.contains("iam-instance-profile") && !made.contains("identity"));
        assert!(there.machines()[0]["cloud"].get("at").is_none());

        // Its commands go to its address, by the name its key is kept under, and need no sign-in.
        there.unset("account");
        there.data(&["--machine", "harbor-box", "sessions"]);
        let ssh = std::fs::read_to_string(there.door.mac.home.join("ssh.log")).unwrap();
        let last = ssh.lines().last().unwrap();
        assert!(last.contains("HostName=203.0.113.10"), "{last}");
        assert!(last.contains("HostKeyAlias=harbor-box."), "{last}");
        assert_eq!(there.calls(), Vec::<String>::new());

        // Signed out, nothing is taken for gone.
        let said = there.delete();
        assert_eq!(
            (&said["state"], &said["why"]),
            (&json!("unsure"), &json!("signed-out"))
        );
        there.create(&["--sign-in"]);
        let asks = there.data(&["machines", "delete", "harbor-box"]);
        assert_eq!(asks["state"], "asks", "{asks}");
        assert_eq!(there.delete()["state"], "gone");
        assert_eq!(there.made(), Vec::<String>::new(), "{cloud}");
        assert_eq!((there.machines(), there.door.keys()), (json!([]), vec![]));
    }
}

#[test]
fn without_a_way_to_pay_nothing_is_made() {
    let aws = At::new("aws");
    for (what, text, why) in [
        ("pays", r#"{"status":"INVALID"}"#, "no-billing"),
        ("state", "PENDING_ACTIVATION", "no-billing"),
        ("state", "SUSPENDED", "billing-closed"),
    ] {
        aws.set(what, text);
        let said = aws.create(&[]);
        assert_eq!(at(&said), ("billing", "", why), "{said}");
        assert!(said["link"]["url"].is_string());
        assert_eq!(at(&aws.go(&[])), ("choose", "", why));
    }
    // What the sign-in may not read does not stop it: Amazon refuses the machine itself.
    aws.set("state", "ACTIVE");
    aws.set(
        "fails",
        "payments|An error occurred (AccessDeniedException)\n",
    );
    assert_eq!(at(&aws.create(&[])).0, "choose");

    let azure = At::new("azure");
    let off = REEF.replace("Enabled", "Disabled");
    let none = r#"{"id":"t-1","state":"Enabled","name":"N/A(tenant level account)","user":{"name":"otter@tide.example"}}"#;
    azure.set("subscriptions", &format!("[{off},{none}]"));
    assert_eq!(at(&azure.create(&[])), ("billing", "", "no-billing"));
    // With two, it asks which.
    let two = REEF.replace("s-1", "s-2").replace("Enabled", "PastDue");
    azure.set("subscriptions", &format!("[{REEF},{two}]"));
    let args = [
        "machines",
        "create",
        "azure",
        "--name",
        "harbor-box",
        "--yes",
    ];
    assert_eq!(azure.said(&args)["ok"], false);
    assert_eq!(azure.machines(), json!([]));
    assert_eq!(at(&azure.go(&["--billing", "s-2"])).0, "network");
    assert_eq!(azure.machines()[0]["cloud"]["project"], "s-2");
    for there in [aws, azure] {
        assert_eq!(there.made(), Vec::<String>::new());
    }
}

#[test]
fn what_is_refused_stops_there_and_goes_on_after_a_fix() {
    for (cloud, says_so, why) in [
        (
            "aws",
            "An error occurred (VcpuLimitExceeded) when calling",
            "quota",
        ),
        (
            "aws",
            "An error occurred (InsufficientInstanceCapacity) when",
            "place-full",
        ),
        (
            "aws",
            "An error occurred (UnauthorizedOperation) when",
            "permission",
        ),
        (
            "aws",
            "An error occurred (PendingVerification) when",
            "billing",
        ),
        ("azure", "ERROR: (QuotaExceeded) cores", "quota"),
        ("azure", "ERROR: (SkuNotAvailable) size", "place-full"),
        ("azure", "ERROR: (AuthorizationFailed) no", "permission"),
    ] {
        let there = At::new(cloud);
        there.set("fails", &format!("{}|{says_so}\n", makes(cloud)));
        let said = there.all(&[]);
        assert_eq!(at(&said), ("create", "", why), "{said}");
        assert_eq!(said["machine"], "none", "{said}");
        there.unset("fails");
        assert_eq!(at(&there.all(&[])).0, "done");
    }
    // One that ends at once, and one that is kept but does not start.
    let aws = At::new("aws");
    aws.set("dies", "");
    let said = aws.all(&[]);
    assert_eq!(
        (at(&said).2, &said["machine"]),
        ("not-started", &json!("none")),
        "{said}"
    );
    let azure = At::new("azure");
    azure.set("provisioned", "Failed");
    let said = azure.all(&[]);
    assert_eq!(
        (at(&said).2, &said["machine"]),
        ("not-started", &json!("there")),
        "{said}"
    );
    says(&said, "costs money until you delete it");
    // An address that was made for one that is not there costs by itself.
    let left = At::new("azure");
    left.set("fails", "vm create|ERROR: (SkuNotAvailable) size\n");
    left.set("left", "");
    let said = left.all(&[]);
    assert_eq!(
        (at(&said).2, &said["machine"]),
        ("place-full", &json!("there")),
        "{said}"
    );
    for there in [aws, azure] {
        assert_eq!(there.delete()["state"], "gone");
        assert_eq!(there.made(), Vec::<String>::new());
    }
}

fn resumes_once(cloud: &'static str, calls: &[&str]) {
    let make = ["machines", "create", cloud, "--name", "harbor-box", "--yes"];
    for call in calls {
        let there = At::new(cloud);
        assert!(there.cut(call, &make), "{call} did not run");
        assert_eq!(at(&there.all(&[])).0, "done", "{call}");
        assert!(!there.made().contains(&"second".to_owned()), "{call}");
    }
}

#[test]
fn aws_resumes_network_setup_without_duplicates() {
    resumes_once(
        "aws",
        &[
            "ec2 create-security-group",
            "ec2 authorize-security-group-ingress",
        ],
    );
}

#[test]
fn aws_resumes_instance_setup_without_duplicates() {
    resumes_once(
        "aws",
        &["ec2 run-instances", "ec2 wait", "ec2 get-console-output"],
    );
}

#[test]
fn azure_resumes_network_setup_without_duplicates() {
    resumes_once(
        "azure",
        &[
            "group create",
            "network nsg create",
            "network nsg rule create",
        ],
    );
}

#[test]
fn azure_resumes_vm_setup_without_duplicates() {
    resumes_once("azure", &["vm create", "vm run-command"]);
}

#[test]
fn an_interrupted_creation_can_be_deleted_even_after_a_second_cut() {
    for cloud in BOTH {
        let make = ["machines", "create", cloud, "--name", "harbor-box", "--yes"];
        let there = At::new(cloud);
        assert!(there.cut(makes(cloud), &make));
        let ends: &[&str] = match cloud {
            "aws" => &["ec2 terminate-instances", "ec2 delete-security-group"],
            _ => &["group delete"],
        };
        for call in ends {
            assert!(
                there.cut(call, &["machines", "delete", "harbor-box", "--yes"]),
                "{call}"
            );
        }
        assert_eq!(there.delete()["state"], "gone");
        assert_eq!(there.made(), Vec::<String>::new(), "{cloud}");
    }
}

#[test]
fn a_machine_that_may_still_cost_is_not_forgotten() {
    for cloud in BOTH {
        let there = At::new(cloud);
        there.all(&[]);
        there.set("stays", "");
        let said = there.delete();
        assert_eq!(
            (&said["state"], &said["why"]),
            (&json!("unsure"), &json!("still-there")),
            "{said}"
        );
        says(&said, "may still cost money");
        assert_eq!(there.machines()[0]["name"], "harbor-box");
        there.unset("stays");
        assert_eq!(there.delete()["state"], "gone");
    }
    // Another account shows nothing, which is not gone.
    let aws = At::new("aws");
    aws.all(&[]);
    aws.set("account", "444455556666");
    assert_eq!(aws.delete()["why"], "signed-out");
    aws.set("account", "111122223333");
    // Without its mark it is not Mesa's to delete, and it costs all the same.
    aws.set("tag", "other");
    let said = aws.delete();
    assert_eq!(
        (&said["state"], &said["why"]),
        (&json!("unsure"), &json!("not-ours")),
        "{said}"
    );
    assert!(aws.made().contains(&"us-east-1.vm".to_owned()));
    aws.unset("tag");
    // An address somebody kept costs without a machine.
    aws.set("kept", "");
    assert_eq!(aws.delete()["why"], "address");
    // A group whose mark was changed is left as it is.
    let azure = At::new("azure");
    azure.all(&[]);
    azure.set("made/s-1.group", "other");
    assert_eq!(azure.delete()["why"], "not-ours");
    assert!(azure.made().contains(&"s-1.vm".to_owned()));
}

#[test]
fn only_this_macs_address_of_now_gets_in() {
    for cloud in BOTH {
        let there = At::new(cloud);
        // An answer that is not one address of one computer opens nothing.
        for odd in ["0.0.0.0", "10.0.0.8", "198.51.100.0/24", "<html>"] {
            *there.from.lock().unwrap() = odd.to_owned();
            assert_eq!(at(&there.all(&[])), ("network", "", "no-address"), "{odd}");
        }
        *there.from.lock().unwrap() = "198.51.100.7\n".to_owned();
        assert_eq!(at(&there.all(&[])).0, "done");

        there.door.set("mode", "silent");
        let test = there.data(&["machines", "test", "harbor-box"]);
        says(&test, "mesa machines let-in harbor-box");
        there.door.set("mode", "");
        // Both have another address now, and the sign-in has ended.
        *there.from.lock().unwrap() = "198.51.100.8\n".to_owned();
        there.set("address", "203.0.113.20");
        there.unset("account");
        let keys = there.door.keys();
        // Rules a person added while they were shut out go too, but not one for something else.
        let (path, rules) = there.rules();
        let more = match cloud {
            "aws" => "0.0.0.0/0 -1 -1 -1\n0.0.0.0/0 tcp 0 65535\n0.0.0.0/0 tcp 443 443\n",
            _ => "* all *\n* wide 20-30\n0.0.0.0/0 web 443\n",
        };
        std::fs::write(path, rules + more).unwrap();
        there.data(&["machines", "let-in", "harbor-box"]);
        assert_eq!(there.lets_in(), "0.0.0.0/0 198.51.100.8/32");
        assert!(there.rules().1.contains("443"), "{cloud}");
        assert_eq!(there.machines()[0]["cloud"]["address"], "203.0.113.20");
        assert_eq!(there.door.keys(), keys);
        there.data(&["--machine", "harbor-box", "sessions"]);
    }
}

#[test]
fn a_key_the_cloud_does_not_say_is_asked_about() {
    for cloud in BOTH {
        let there = At::new(cloud);
        there.set("quiet", "");
        let said = there.all(&[]);
        assert_eq!(at(&said), ("connect", "yes", ""), "{said}");
        assert_eq!(said["fingerprint"], PRINT);
        assert_eq!(at(&there.go(&["--trust", PRINT])).0, "install");
    }
}

#[test]
fn only_a_person_and_only_a_known_cloud() {
    let there = At::new("aws");
    let session = [("MESA_SESSION_ID", "abcd1234")];
    for args in [
        ["machines", "create", "aws", "--yes", "--json"],
        ["machines", "let-in", "harbor-box", "--json", "--json"],
    ] {
        assert_eq!(there.door.mac.said(&args, "", &session)["ok"], false);
    }
    assert_eq!(there.said(&["machines", "create", "hetzner"])["ok"], false);
    assert_eq!(there.calls(), Vec::<String>::new());
    for flag in ["--project=x", "--billing=x", "--open-network"] {
        assert_eq!(
            there.said(&["machines", "create", "aws", flag])["ok"],
            false
        );
    }
    assert_eq!(there.calls(), Vec::<String>::new());
    // One of another cloud is not gone on with here.
    there.go(&[]);
    let args = [
        "machines",
        "create",
        "azure",
        "--name",
        "harbor-box",
        "--yes",
    ];
    assert_eq!(there.said(&args)["ok"], false);
}
