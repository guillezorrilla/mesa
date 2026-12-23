//! `mesa share store guide`, `name` and `connect`: an own bucket set up in steps, the commands run
//! against a fake aws and gcloud, and the bucket tried at a fake store.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bucket::{ACCESS, S3, SECRET};
use common::cloud::Cloud;
use common::share::nowhere_but_the_keychain;
use serde_json::{Value, json};

fn guide(live: &Live, provider: &str, flags: &[&str]) -> Value {
    let args = [&["share", "store", "guide", provider, "--json"], flags].concat();
    live.said(&args, "", &[("TZ", "Europe/Berlin")])
}

fn command(live: &Live, provider: &str, flags: &[&str]) -> String {
    let said = guide(live, provider, flags);
    let command = said["data"]["command"].as_str();
    command.unwrap_or_else(|| panic!("{said}")).to_owned()
}

fn connect(s3: &S3, live: &Live, provider: &str, flags: &[&str], paste: &str) -> Value {
    s3.say(
        live,
        &[&["share", "store", "connect", provider], flags].concat(),
        paste,
    )
}

const NEW: [&str; 2] = ["--bucket", "lantern-cove"];
const HAVE: [&str; 3] = ["--have", "--bucket", "lantern-cove"];

#[test]
fn a_new_bucket_is_filled_in_with_the_nearest_place_first() {
    let live = Live::new();
    let said = guide(&live, "aws", &[]);
    let data = &said["data"];
    let options = &data["options"];
    assert_eq!(options["place"], "eu-central-1", "{said}");
    assert_eq!(options["placeName"], "Frankfurt, Germany");
    assert_eq!(
        (&options["days"], &options["folder"], &options["key"]),
        (&json!(8), &json!("mesa-shares"), &json!("mesa-shares"))
    );
    let name = options["bucket"].as_str().unwrap();
    assert!(
        name.starts_with("mesa-shares-") && name.len() == 18,
        "{name}"
    );
    assert_eq!(data["places"][0]["id"], "eu-central-1");
    // Each step of a provider without a terminal has its page and what to press there.
    for (provider, first) in [("r2", "Create bucket"), ("b2", "Create a Bucket")] {
        let said = guide(&live, provider, &NEW);
        let steps = said["data"]["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 4, "{said}");
        assert!(steps[0]["lines"].to_string().contains(first));
        assert!(
            steps
                .iter()
                .all(|s| s["url"].as_str().unwrap().starts_with("https://"))
        );
        assert_eq!(said["data"]["command"], Value::Null);
    }
    let rule = guide(
        &live,
        "r2",
        &[&NEW[..], &["--only", "rule", "--days", "30"]].concat(),
    );
    assert_eq!(rule["data"]["steps"].as_array().unwrap().len(), 1);
    assert!(
        rule["data"]["steps"][0]["lines"]
            .to_string()
            .contains("30 days")
    );
}

#[test]
fn nothing_typed_adds_to_the_command() {
    let live = Live::new();
    let first = |command: &str| command.lines().nth(1).unwrap().to_owned();
    let rest = |command: &str| command.lines().skip(2).collect::<Vec<_>>().join("\n");
    let plain = command(&live, "aws", &NEW);
    for provider in ["aws", "gcs"] {
        for evil in [
            "cove'; touch pwned; '",
            "cove\nMESA\ntouch pwned",
            "$(touch pwned)",
            "`touch pwned`",
            "cove && touch pwned",
            "cove\\",
            "cove\"x",
            "../cove",
            "cove*",
            "",
        ] {
            for flag in ["--folder", "--key", "--place", "--days", "--bucket"] {
                let given = format!("{flag}={evil}");
                let said = guide(&live, provider, &[&given]);
                assert_eq!(said["ok"], false, "{provider} took {given}");
                let said = guide(&live, provider, &["--have", "--bucket=cove", &given]);
                assert_eq!(said["ok"], false, "{provider} took {given} with --have");
            }
        }
    }
    let mine = command(
        &live,
        "aws",
        &[
            "--bucket=tide-pool",
            "--folder=a.B_c-1/d",
            "--days=30",
            "--key=tide-key",
        ],
    );
    assert_eq!(rest(&mine), rest(&plain));
    assert_eq!(
        first(&mine),
        "name='tide-pool' region='eu-central-1' folder='a.B_c-1/d' days='30' key='tide-key' make='new' page='https://mesaai.dev' before='https://mesa-hq.pages.dev'"
    );
}

#[test]
fn aws_makes_a_private_bucket_a_narrow_key_and_the_rules_and_can_run_again() {
    let live = Live::new();
    let cloud = Cloud::new(&live);
    let made = command(&live, "aws", &NEW);
    // One cut short runs nothing at all.
    let cut = cloud.paste(&format!("{}\n", &made[..made.len() - 40]));
    assert_eq!(
        cloud.calls().matches("aws s3api create").count(),
        0,
        "{}",
        cut.said
    );

    let ran = cloud.paste(&made);
    assert!(ran.ok, "{}", ran.said);
    assert_eq!(
        ran.line,
        "mesa-bucket:aws:lantern-cove:eu-central-1:mesa-shares:8:mesa-shares:AKCOVE1:tide/secret+lantern=:end"
    );
    let policy: Value =
        serde_json::from_str(&cloud.read("users/mesa-shares.policy").unwrap()).unwrap();
    assert_eq!(
        policy["Statement"],
        json!([{"Effect": "Allow", "Action": ["s3:PutObject", "s3:GetObject", "s3:DeleteObject"],
            "Resource": "arn:aws:s3:::lantern-cove/mesa-shares/*"}])
    );
    let rule: Value =
        serde_json::from_str(&cloud.read("buckets/lantern-cove/lifecycle").unwrap()).unwrap();
    assert_eq!(rule["Rules"][0]["Expiration"]["Days"], 8);
    assert_eq!(rule["Rules"][0]["Filter"]["Prefix"], "mesa-shares/");
    let cors: Value =
        serde_json::from_str(&cloud.read("buckets/lantern-cove/cors").unwrap()).unwrap();
    assert_eq!(
        cors["CORSRules"][0]["AllowedOrigins"],
        json!(["https://mesaai.dev", "https://mesa-hq.pages.dev"])
    );
    assert!(cloud.read("buckets/lantern-cove/closed").is_some());

    cloud.calls();
    let again = cloud.paste(&made);
    assert!(again.ok, "{}", again.said);
    let calls = cloud.calls();
    assert!(
        !calls.contains("create-bucket") && !calls.contains("create-user"),
        "{calls}"
    );
    // AWS allows a user two keys, and Mesa deletes none.
    let third = cloud.paste(&made);
    assert!(
        !third.ok && third.said.contains("two keys already"),
        "{}",
        third.said
    );
    assert!(!cloud.calls().contains("delete"));
}

#[test]
fn a_command_changes_nothing_it_did_not_make() {
    let live = Live::new();
    let changes = |calls: &str| {
        calls
            .lines()
            .filter(|c| {
                ["create", "put-", "update", "add-iam", "enable "]
                    .iter()
                    .any(|w| c.contains(w))
            })
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    for provider in ["aws", "gcs"] {
        let refused = |setup: &[(&str, &str)], flags: &[&str], why: &str| {
            let cloud = Cloud::new(&live);
            for (path, text) in setup {
                cloud.put(path, text);
            }
            let ran = cloud.paste(&command(&live, provider, flags));
            assert!(
                !ran.ok && ran.said.contains("Stopped:") && ran.said.contains(why),
                "{}",
                ran.said
            );
            let changed = changes(&cloud.calls());
            assert_eq!(changed, Vec::<String>::new(), "{provider}: {why}");
            std::fs::remove_dir_all(live.home.parent().unwrap().join("cloud")).unwrap();
        };
        let region = ("buckets/lantern-cove/region", "eu-west-1\n");
        // Their own bucket of that name, one of somebody else, and none.
        refused(&[("iam", "on"), region], &NEW, "already have a bucket");
        refused(
            &[("iam", "on"), ("buckets/lantern-cove.foreign", "")],
            &NEW,
            "",
        );
        refused(&[("iam", "on")], &HAVE, "no bucket named");
        let user = match provider {
            "aws" => "users/mesa-shares",
            _ => "users/mesa-shares@lantern-cove.iam.gserviceaccount.com",
        };
        refused(
            &[("iam", "on"), region, (user, "somebody\n")],
            &HAVE,
            "Choose another name for the key",
        );
        refused(
            &[("iam", "on"), (user, "somebody\n")],
            &NEW,
            "Choose another name for the key",
        );
    }
    // One of Mesa's in another project is not this one's to change.
    let cloud = Cloud::new(&live);
    cloud.put("buckets/lantern-cove/region", "EUROPE-WEST3\n");
    cloud.put("buckets/lantern-cove/tag", "mesa\n");
    cloud.put("buckets/lantern-cove/elsewhere", "");
    let ran = cloud.paste(&command(&live, "gcs", &NEW));
    assert!(
        !ran.ok && ran.said.contains("already have a bucket"),
        "{}",
        ran.said
    );
    assert_eq!(changes(&cloud.calls()), Vec::<String>::new());
    cloud.put("buckets/lantern-cove/fine", "");
    let ran = cloud.paste(&command(&live, "gcs", &HAVE));
    assert!(
        !ran.ok && ran.said.contains("uniform access"),
        "{}",
        ran.said
    );
    assert_eq!(changes(&cloud.calls()), Vec::<String>::new());
}

#[test]
fn a_bucket_they_have_keeps_its_rules_and_gets_the_ones_it_has_none_of() {
    let live = Live::new();
    let cloud = Cloud::new(&live);
    cloud.put("buckets/lantern-cove/region", "eu-west-1\n");
    let ran = cloud.paste(&command(&live, "aws", &HAVE));
    assert!(
        ran.ok && ran.line.contains(":eu-west-1:mesa-shares:8:"),
        "{}",
        ran.said
    );
    let calls = cloud.calls();
    assert!(
        !calls.contains("public-access-block") && !calls.contains("put-bucket-tagging"),
        "{calls}"
    );
    // Mesa's own rule can be changed later, by a command that makes no key.
    let ran = cloud.paste(&command(
        &live,
        "aws",
        &["--only=rule", "--bucket=lantern-cove", "--days=30"],
    ));
    assert!(ran.line.ends_with(":30:mesa-shares:::end"), "{}", ran.said);
    assert!(
        cloud
            .read("buckets/lantern-cove/lifecycle")
            .unwrap()
            .contains(r#""Days":30"#)
    );
    assert!(!cloud.calls().contains("aws iam"));

    let theirs = [
        (
            "aws",
            "lifecycle",
            r#"{"Rules":[{"ID":"tides","Status":"Enabled"}]}"#,
        ),
        (
            "gcs",
            "lifecycle",
            r#"{"rule": [{"action": {"type": "Delete"}, "condition": {"age": 900}}]}"#,
        ),
        ("aws", "cors", "theirs"),
        ("gcs", "cors", r#"[{"origin": ["https://cove.example"]}]"#),
    ];
    for (provider, kind, rule) in theirs {
        let key = format!("tide-{provider}-{kind}");
        let bucket = format!("--bucket=lantern-{kind}");
        let path = format!("buckets/lantern-{kind}/{kind}");
        cloud.put(&format!("buckets/lantern-{kind}/region"), "eu-west-1\n");
        cloud.put(&path, rule);
        let ran = cloud.paste(&command(
            &live,
            provider,
            &["--have", &bucket, "--key", &key],
        ));
        assert!(
            ran.ok && ran.said.contains("left as they are"),
            "{}",
            ran.said
        );
        assert_eq!(cloud.read(&path).unwrap(), rule);
        assert_eq!(
            ran.line.contains(":left:"),
            kind == "lifecycle",
            "{}",
            ran.line
        );
        std::fs::remove_dir_all(live.home.parent().unwrap().join("cloud/buckets")).unwrap();
    }
    // A rule that cannot be read is not written over.
    let mut cloud = cloud;
    cloud.fails = "get-bucket-lifecycle-configuration";
    cloud.put("buckets/lantern-cove/region", "eu-west-1\n");
    cloud.calls();
    let ran = cloud.paste(&command(&live, "aws", &HAVE));
    assert!(!ran.ok && ran.said.contains("Stopped:"), "{}", ran.said);
    assert!(!cloud.calls().contains("put-bucket"));
}

#[test]
fn a_bucket_that_could_not_be_marked_says_how_to_go_on() {
    let live = Live::new();
    for (provider, fails) in [("aws", "put-bucket-tagging"), ("gcs", "--update-labels")] {
        let mut cloud = Cloud::new(&live);
        cloud.fails = fails;
        let ran = cloud.paste(&command(&live, provider, &NEW));
        assert!(
            !ran.ok && ran.said.contains("choose Use one I have"),
            "{}",
            ran.said
        );
        assert!(!ran.said.contains("safe to paste it again"), "{}", ran.said);
        cloud.fails = "";
        let ran = cloud.paste(&command(&live, provider, &HAVE));
        assert!(ran.ok && ran.line.ends_with(":end"), "{}", ran.said);
        std::fs::remove_dir_all(live.home.parent().unwrap().join("cloud")).unwrap();
    }
}

#[test]
fn a_project_without_billing_stops_and_says_so() {
    let live = Live::new();
    let mut cloud = Cloud::new(&live);
    cloud.fails = "buckets create";
    let ran = cloud.paste(&command(&live, "gcs", &NEW));
    assert!(
        !ran.ok && ran.said.contains("turn billing on"),
        "{}",
        ran.said
    );
    let calls = cloud.calls();
    assert!(
        calls
            .trim_end()
            .lines()
            .last()
            .unwrap()
            .contains("buckets create"),
        "{calls}"
    );
}

#[test]
fn google_makes_the_same_and_says_when_a_company_forbids_the_key() {
    let live = Live::new();
    let mut cloud = Cloud::new(&live);
    let made = command(&live, "gcs", &NEW);
    let ran = cloud.paste(&made);
    assert!(ran.ok, "{}", ran.said);
    assert_eq!(
        ran.line,
        "mesa-bucket:gcs:lantern-cove:europe-west3:mesa-shares:8:mesa-shares:GOOGCOVE1:tide/secret+lantern=:end"
    );
    let calls = cloud.calls();
    assert!(
        calls.contains("--public-access-prevention")
            && calls.contains("--role=roles/storage.objectUser")
    );
    assert_eq!(
        cloud.read("buckets/lantern-cove/binding").unwrap(),
        r#"expression=resource.name.startsWith("projects/_/buckets/lantern-cove/objects/mesa-shares/"),title=mesa-shares"#
    );
    let again = cloud.paste(&made);
    assert!(again.ok, "{}", again.said);
    let calls = cloud.calls();
    assert!(
        !calls.contains("buckets create")
            && !calls.contains("accounts create")
            && !calls.contains("services enable")
    );
    let longer = cloud.paste(&command(
        &live,
        "gcs",
        &["--only=rule", "--bucket=lantern-cove", "--days=20"],
    ));
    assert!(longer.line.contains(":20:"), "{}", longer.said);
    cloud.fails = "hmac create";
    let forbidden = cloud.paste(&made);
    assert!(
        !forbidden.ok && forbidden.said.contains("A company can forbid"),
        "{}",
        forbidden.said
    );
    assert!(!forbidden.said.contains("mesa-bucket:"));
}

#[test]
fn the_line_connects_the_bucket_with_the_key_in_the_keychain_alone() {
    let live = Live::new();
    let (cloud, s3) = (Cloud::new(&live), S3::new(&live));
    let line = cloud.paste(&command(&live, "aws", &NEW)).line;
    let said = connect(&s3, &live, "aws", &NEW, &line);
    let data = &said["data"];
    assert_eq!(data["store"], "own", "{said}");
    assert_eq!(
        data["bucket"]["endpoint"],
        "https://s3.eu-central-1.amazonaws.com"
    );
    let setup = &data["setup"];
    assert_eq!(
        (
            &setup["provider"],
            &setup["placeName"],
            &setup["days"],
            &setup["key"]
        ),
        (
            &json!("aws"),
            &json!("Frankfurt, Germany"),
            &json!(8),
            &json!("mesa-shares")
        )
    );
    assert_eq!(data["tested"]["passed"], true);
    assert!(!said.to_string().contains(SECRET));
    nowhere_but_the_keychain(&live, SECRET);
    assert!(s3.state.lock().unwrap().objects.is_empty());
    // The days changed by a line without a key keep the one there is.
    let rule = line
        .replace(":8:", ":30:")
        .replace("AKCOVE1:tide/secret+lantern=", ":");
    let said = connect(&s3, &live, "aws", &[], &rule);
    assert_eq!(said["data"]["setup"]["days"], 30, "{said}");
    // A new key made no rule: the days there are stay, also when the command was given others.
    let key = command(&live, "aws", &["--only=key", "--bucket=lantern-cove"]);
    let line = cloud.paste(&key).line;
    assert!(line.contains(":kept:"), "{line}");
    let said = connect(&s3, &live, "aws", &[], &line);
    assert_eq!(said["data"]["setup"]["days"], 30, "{said}");
    let other = rule.replace("lantern-cove", "lantern-two");
    assert_eq!(
        connect(&s3, &live, "aws", &[], &other)["error"]["details"]["reason"],
        "paste"
    );
}

#[test]
fn what_is_wrong_is_said_with_its_step_and_nothing_is_saved() {
    let live = Live::new();
    let s3 = S3::new(&live);
    s3.set(&live, "lantern", ACCESS);
    s3.say(&live, &["share", "store", "use", "own"], "");
    let line = |name: &str, access: &str| {
        format!("mesa-bucket:aws:{name}:eu-west-1:mesa-shares:8:mesa-shares:{access}:{SECRET}:end")
    };
    let refused = |flags: &[&str], paste: &str| {
        let said = connect(&s3, &live, "aws", flags, paste);
        assert_eq!(said["ok"], false, "{said}");
        assert!(!said.to_string().contains(SECRET), "{said}");
        let now = s3.say(&live, &["share", "store", "show"], "");
        assert_eq!(
            now["data"]["bucket"]["bucket"], "lantern",
            "the bucket before is gone"
        );
        said["error"].clone()
    };
    let why = |error: &Value| {
        (
            error["details"]["reason"].clone(),
            error["details"]["step"].clone(),
        )
    };
    let good = line("lantern-cove", ACCESS);
    assert_eq!(
        refused(&[], &good[..good.len() - 9])["details"]["reason"],
        "paste"
    );
    assert_eq!(
        why(&refused(&["--bucket=lantern-two"], &good)),
        (json!("other_bucket"), json!("make"))
    );
    assert_eq!(
        why(&refused(&[], &line("lantern-cove", "AKWRONG1"))),
        (json!("credentials"), json!("make"))
    );
    assert_eq!(
        why(&refused(&[], &line("tidepool", ACCESS))),
        (json!("bucket"), json!("make"))
    );
    s3.state.lock().unwrap().wide = true;
    let wide = refused(&[], &good);
    assert_eq!(why(&wide), (json!("too_much"), json!("make")));
    assert!(
        wide["message"].as_str().unwrap().contains("list the files"),
        "{wide}"
    );
    s3.state.lock().unwrap().wide = false;
    s3.state.lock().unwrap().public = true;
    let open = refused(&[], &good);
    assert_eq!(open["details"]["reason"], "public");
    assert!(
        open["message"]
            .as_str()
            .unwrap()
            .contains("Block all public access"),
        "{open}"
    );
    s3.state.lock().unwrap().public = false;
    // Rules of their own for a browser are no reason to refuse: the text to add comes with it.
    s3.state.lock().unwrap().cors = None;
    let left = good.replace(":8:", ":left:");
    let said = connect(&s3, &live, "aws", &[], &left);
    assert_eq!(said["data"]["tested"]["passed"], false, "{said}");
    assert!(
        said["data"]["tested"]["corsRule"]
            .as_str()
            .unwrap()
            .contains("AllowedOrigins")
    );
    assert!(
        said["data"]["tested"]["deleteRule"]
            .as_str()
            .unwrap()
            .contains("mesa-shares/")
    );
    assert_eq!(said["data"]["setup"]["days"], Value::Null);
}

#[test]
fn cloudflare_and_backblaze_pages_connect_and_say_where_the_bucket_is() {
    let live = Live::new();
    let s3 = S3::new(&live);
    let (id, account) = ("0a".repeat(16), "2c".repeat(16));
    s3.state.lock().unwrap().access = Some(id.clone());
    let page = format!(
        "Access Key ID\n{id}\nSecret Access Key\n{}\nhttps://{account}.r2.cloudflarestorage.com",
        "1b".repeat(32)
    );
    let eu = [&NEW[..], &["--place", "eu"]].concat();
    let said = connect(&s3, &live, "r2", &eu, &page);
    assert_eq!(
        said["data"]["bucket"]["endpoint"],
        format!("https://{account}.eu.r2.cloudflarestorage.com"),
        "{said}"
    );
    let page_eu = page.replace(".r2.", ".eu.r2.");
    let said = connect(&s3, &live, "r2", &NEW, &page_eu);
    assert_eq!(said["data"]["setup"]["place"], "eu", "{said}");
    // With no paste, the key there is and the new days.
    let days = connect(&s3, &live, "r2", &[&eu[..], &["--days", "12"]].concat(), "");
    assert_eq!(days["data"]["setup"]["days"], 12, "{days}");
    // What is not said again stays as it was set.
    let own = ["--folder", "harbour", "--key", "harbour-key"];
    let said = connect(&s3, &live, "r2", &[&eu[..], &own].concat(), &page);
    assert_eq!(said["data"]["bucket"]["prefix"], "harbour/", "{said}");
    let rule = [&["--only", "rule"], &NEW[..], &["--days", "20"]].concat();
    let said = connect(&s3, &live, "r2", &rule, "");
    assert_eq!(said["data"]["bucket"]["prefix"], "harbour/", "{said}");
    let setup = &said["data"]["setup"];
    assert_eq!(
        (&setup["place"], &setup["key"], &setup["days"]),
        (&json!("eu"), &json!("harbour-key"), &json!(20))
    );
    let said = connect(
        &s3,
        &live,
        "r2",
        &[&rule[..], &["--folder", "tides"]].concat(),
        "",
    );
    assert_eq!(said["data"]["bucket"]["prefix"], "tides/", "{said}");

    let id = format!("004{}", "0".repeat(22));
    s3.state.lock().unwrap().access = Some(id.clone());
    let page = format!("keyID:\n{id}\napplicationKey:\nK004{}", "t".repeat(27));
    let said = connect(&s3, &live, "b2", &NEW, &page);
    assert_eq!(
        said["data"]["bucket"]["endpoint"], "https://s3.us-west-004.backblazeb2.com",
        "{said}"
    );
    nowhere_but_the_keychain(&live, &"t".repeat(27));
}

#[test]
fn a_name_is_checked_as_it_is_typed() {
    let live = Live::new();
    let s3 = S3::new(&live);
    let state = |provider: &str, name: &str| {
        let said = s3.say(&live, &["share", "store", "name", provider, name], "");
        said["data"].clone()
    };
    assert_eq!(state("aws", "tide-pool")["state"], "free");
    let taken = state("gcs", "lantern-cove");
    assert_eq!(taken["state"], "taken", "{taken}");
    assert!(
        taken["suggestion"]
            .as_str()
            .unwrap()
            .starts_with("lantern-cove-")
    );
    assert_eq!(state("aws", "Lantern Cove")["state"], "wrong");
    let own = state("r2", "lantern-cove");
    assert!(
        own["message"]
            .as_str()
            .unwrap()
            .contains("your own Cloudflare account")
    );
    let asked = s3.state.lock().unwrap().heard.len();
    assert_eq!(asked, 2);
}
