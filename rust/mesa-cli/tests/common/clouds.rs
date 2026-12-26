//! Amazon and Microsoft for the machines Mesa makes there (ADR-0060): a fake `aws` and `az` that keep what is made
//! as files in a folder, with every call in `calls`. A call they do not know fails, so one that changes shows here.
//! The machine is the door's.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::door::{Door, KEY};
use super::http;

/// What both begin with: the call, what `fails` says to it, and a cut that ends Mesa when the call is done.
const HEAD: &str = r#"C=@C@
line=$(printf '%s ' "$@" | tr '\n' ' ')
echo "$line" >>"$C/calls"
opt() { local f=$1; shift; while [ $# -gt 0 ]; do [ "$1" = "$f" ] && { printf '%s' "$2"; return; }; shift; done; }
no() { echo "$1" >&2; exit 254; }
if [ -f "$C/fails" ]; then
  IFS='|' read -r call said <"$C/fails"
  case "$line" in "$call"*) no "$said" ;; esac
fi
cut() { [ -f "$C/cut" ] && case "$line" in "$(cat "$C/cut")"*) rm "$C/cut"; kill -9 $PPID; exit 1 ;; esac; }
trap cut EXIT
key_in() { mkdir -p "@THERE@/.ssh"; printf '%s\n' "$1" >"@THERE@/.ssh/authorized_keys"; }
made() { [ -f "$C/made/$1" ]; }
"#;

const AWS: &str = r#"[ "$AWS_CONFIG_FILE" = "$HOME/.mesa/.aws/config" ] || no 'the config of the person'
r=$(opt --region "$@")
mark=$(cat "$C/made/mark" 2>/dev/null)
case "$line" in *"tag:mesa,Values="*) [ "$(echo "$line" | sed 's/.*tag:mesa,Values=\([0-9a-f]*\).*/\1/')" = "$mark" ] || r=none ;; esac
case "$1" in login) ;; *) [ -f "$C/account" ] || no 'Unable to locate credentials. You can configure credentials by running "aws login".' ;; esac
case "$1 $2" in
  "login "*) echo 111122223333 >"$C/account" ;;
  "sts get-caller-identity") echo "{\"Account\":\"$(cat "$C/account")\",\"Arn\":\"arn:aws:iam::1:user/otter\"}" ;;
  "account get-account-information") echo "{\"AccountState\":\"$(cat "$C/state")\"}" ;;
  "payments list-payment-instruments") echo "{\"paymentInstrumentSummaries\":[$(cat "$C/pays")]}" ;;
  "organizations describe-organization") no 'An error occurred (AWSOrganizationsNotInUseException) when calling the DescribeOrganization operation' ;;
  "ec2 describe-security-groups")
    made "$r.group" || { echo '{"SecurityGroups":[]}'; exit; }
    echo '{"SecurityGroups":[{"GroupId":"sg-1"}]}' ;;
  "ec2 describe-security-group-rules")
    awk 'NF { printf "%s{\"SecurityGroupRuleId\":\"%d\",\"IsEgress\":false,\"CidrIpv4\":\"%s\",\"IpProtocol\":\"%s\",\"FromPort\":%d,\"ToPort\":%d}", s, NR, $1, $2, $3, $4; s="," }
      BEGIN { printf "{\"SecurityGroupRules\":[" } END { print "]}" }' "$C/made/$r.group" ;;
  "ec2 create-security-group")
    opt --tag-specifications "$@" | sed 's/.*Value=\([0-9a-f]*\).*/\1/' >"$C/made/mark"
    : >"$C/made/$r.group"; echo '{"GroupId":"sg-1"}' ;;
  "ec2 authorize-security-group-ingress") echo "$(opt --cidr "$@") tcp 22 22" >>"$C/made/$r.group" ;;
  "ec2 revoke-security-group-ingress")
    gone=" $(echo "$line" | sed 's/.*--security-group-rule-ids \(.*\) --region.*/\1/') "
    awk -v gone="$gone" 'index(gone, " " NR " ") == 0' "$C/made/$r.group" >"$C/rest"; mv "$C/rest" "$C/made/$r.group" ;;
  "ec2 delete-security-group") made "$r.vm" && no '(DependencyViolation)'; rm "$C/made/$r.group" ;;
  "ssm get-parameter") echo '{"Parameter":{"Value":"ami-1"}}' ;;
  "ec2 describe-images") echo '{"Images":[{"RootDeviceName":"/dev/sda1"}]}' ;;
  "ec2 run-instances")
    made "$r.vm" && touch "$C/made/second"
    key_in "$(opt --user-data "$@" | grep -o 'ssh-ed25519 [A-Za-z0-9+/=]*')"
    echo running >"$C/made/$r.vm"; touch "$C/made/$r.disk"; echo '{"Instances":[{"InstanceId":"i-1"}]}' ;;
  "ec2 wait") if [ "$3" = instance-running ] && [ -f "$C/dies" ]; then rm "$C/made/$r.vm" "$C/made/$r.disk"; no 'Waiter InstanceRunning failed'; fi ;;
  "ec2 describe-instances")
    tag=$(cat "$C/tag" 2>/dev/null || echo "$mark")
    case "$line" in *"tag:mesa"*) [ "$tag" = "$mark" ] || r=none ;; esac
    made "$r.vm" || { echo '{"Reservations":[]}'; exit; }
    echo "{\"Reservations\":[{\"Instances\":[{\"InstanceId\":\"i-1\",\"Tags\":[{\"Key\":\"mesa\",\"Value\":\"$tag\"}],\"State\":{\"Name\":\"$(cat "$C/made/$r.vm")\"},\"PublicIpAddress\":\"$(cat "$C/address")\"}]}]}" ;;
  "ec2 describe-volumes") if made "$r.disk"; then echo '{"Volumes":[{"VolumeId":"vol-1"}]}'; else echo '{"Volumes":[]}'; fi ;;
  "ec2 get-console-output") [ -f "$C/quiet" ] && { echo '{}'; exit; }; printf '%s\n' '{"Output":"low tide\r\n-----BEGIN SSH HOST KEY KEYS-----\r\n@KEY@ root@reef\r\n-----END SSH HOST KEY KEYS-----\r\n"}' ;;
  "ec2 terminate-instances") [ -f "$C/stays" ] || rm "$C/made/$r.vm"; touch "$C/made/$r.disk" ;;
  "ec2 delete-volume") rm "$C/made/$r.disk" ;;
  "ec2 describe-addresses") if [ -f "$C/kept" ]; then echo "{\"Addresses\":[{\"PublicIp\":\"$(cat "$C/address")\"}]}"; else echo '{"Addresses":[]}'; fi ;;
  *) echo "fake aws: $line" >&2; exit 99 ;;
esac
"#;

const AZ: &str = r#"[ "$AZURE_CONFIG_DIR" = "$HOME/.mesa/.azure" ] || no 'the config of the person'
g=$(opt --subscription "$@")
case "$1 $2" in "login "* | "account "*) ;; *) [ -f "$C/account" ] || no "ERROR: Please run 'az login' to setup account." ;; esac
case "$1 $2 $3" in
  "login "*) touch "$C/account" ;;
  "account list "*) if [ -f "$C/account" ]; then cat "$C/subscriptions"; else echo '[]'; fi ;;
  "account clear "*) rm -f "$C/account" ;;
  "account get-access-token "*) [ -f "$C/account" ] || no "ERROR: Please run 'az login' to setup account."; echo '"later"' ;;
  "group exists "*) if made "$g.group"; then echo true; else echo false; fi ;;
  "group show "*) echo "{\"tags\":{\"mesa\":\"$(cat "$C/made/$g.group")\"}}" ;;
  "provider register "*) ;;
  "group create "*) m=$(opt --tags "$@"); echo "${m#mesa=}" >"$C/made/$g.group"; echo '{}' ;;
  "network nsg create") touch "$C/made/$g.nsg"; echo '{}' ;;
  "network nsg rule")
    case $4 in
      list)
        awk 'NF { printf "%s{\"name\":\"%s\",\"direction\":\"Inbound\",\"access\":\"Allow\",\"protocol\":\"Tcp\",\"destinationPortRange\":\"%s\"}", s, $2, $3; s="," }
          BEGIN { printf "[" } END { print "]" }' "$C/made/$g.nsg" ;;
      delete) awk -v name="$(opt --name "$@")" '$2 != name' "$C/made/$g.nsg" >"$C/rest"; mv "$C/rest" "$C/made/$g.nsg" ;;
      create) echo "$(opt --source-address-prefixes "$@") ssh 22" >>"$C/made/$g.nsg" ;;
    esac ;;
  "resource list "*)
    if made "$g.vm"; then echo '[{"type":"Microsoft.Compute/virtualMachines"}]'
    elif [ -f "$C/left" ]; then echo '[{"type":"Microsoft.Network/publicIPAddresses"}]'
    else echo '[{"type":"Microsoft.Network/networkSecurityGroups"}]'; fi ;;
  "vm list "*)
    made "$g.vm" || { echo '[]'; exit; }
    echo "[{\"name\":\"buoy\"},{\"name\":\"$(cat "$C/made/$g.vm.name")\",\"provisioningState\":\"$(cat "$C/provisioned" 2>/dev/null || echo Succeeded)\",\"powerState\":\"VM $(cat "$C/made/$g.vm")\",\"publicIps\":\"$(cat "$C/address")\"}]" ;;
  "vm create "*)
    made "$g.vm" && touch "$C/made/second"
    key_in "$(opt --ssh-key-values "$@")"
    opt --name "$@" >"$C/made/$g.vm.name"; echo running >"$C/made/$g.vm"; echo '{}' ;;
  "vm run-command "*) [ -f "$C/quiet" ] && no 'ERROR: low tide'; printf '%s\n' '{"value":[{"message":"Enable succeeded: \n[stdout]\n@KEY@ root@reef\n\n[stderr]\n"}]}' ;;
  "group delete "*) [ -f "$C/stays" ] || rm "$C/made/$g".* ;;
  *) echo "fake az: $line" >&2; exit 99 ;;
esac
"#;

pub const REEF: &str =
    r#"{"id":"s-1","state":"Enabled","name":"Reef","user":{"name":"otter@tide.example"}}"#;

// With --yes the longest path is network, create, connect, install, done.
const STEPS: usize = 5;

/// Only a signal after the fake consumed the requested cut counts as an interruption.
pub fn cut_at(folder: &Path, call: &str, mut run: impl FnMut() -> Option<i32>) -> bool {
    let marker = folder.join("cut");
    std::fs::write(&marker, call).unwrap();
    (0..STEPS).any(|_| run().is_none()) && !marker.try_exists().unwrap()
}

pub fn until_stopped(mut go: impl FnMut() -> Value) -> Value {
    for _ in 0..STEPS {
        let said = go();
        assert!(said["at"] != "sign-in", "nobody is signed in: {said}");
        if said["at"] == "done" || said.get("why").is_some() || said.get("needs").is_some() {
            return said;
        }
    }
    panic!("machine creation did not stop in {STEPS} steps");
}

/// Where a run stands: its part, what it asks, and what stopped it.
pub fn at(said: &Value) -> (&str, &str, &str) {
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    (text("at"), text("needs"), text("why"))
}

pub fn says(said: &Value, words: &str) {
    assert!(said["message"].as_str().unwrap().contains(words), "{said}");
}

pub struct At {
    /// Its id for Mesa.
    pub cloud: &'static str,
    pub door: Door,
    pub folder: PathBuf,
    base: String,
    /// What the page that says this Mac's address answers.
    pub from: Arc<Mutex<String>>,
    /// How often it was asked.
    pub asked: Arc<Mutex<usize>>,
}

impl At {
    /// Signed in, with a way to pay.
    pub fn new(cloud: &'static str) -> At {
        let door = Door::new();
        let folder = door.mac.root.join("cloud");
        std::fs::create_dir_all(folder.join("made")).unwrap();
        for (name, body) in [("aws", AWS), ("az", AZ)] {
            let tool = [HEAD, body].concat();
            let tool = tool
                .replace("@C@", &folder.to_string_lossy())
                .replace("@THERE@", &door.there.home.to_string_lossy())
                .replace("@KEY@", KEY);
            door.mac.tool(name, &tool);
        }
        door.there.tool("cloud-init", "");
        let from = Arc::new(Mutex::new("198.51.100.7\n".to_owned()));
        let asked = Arc::new(Mutex::new(0));
        let (says, counts) = (from.clone(), asked.clone());
        let base = http::serve(&door.mac, move |_| {
            *counts.lock().unwrap() += 1;
            Some((200, String::new(), says.lock().unwrap().clone().into()))
        });
        let at = At {
            cloud,
            door,
            folder,
            base,
            from,
            asked,
        };
        at.set("account", "111122223333");
        at.set("state", "ACTIVE");
        at.set("pays", r#"{"status":"INVALID"},{"status":"ACTIVE"}"#);
        at.set("subscriptions", &format!("[{REEF}]"));
        at.set("address", "203.0.113.10");
        at
    }

    pub fn set(&self, what: &str, text: &str) {
        std::fs::write(self.folder.join(what), text).unwrap();
    }

    pub fn unset(&self, what: &str) {
        let _ = std::fs::remove_file(self.folder.join(what));
    }

    /// The names of what is there and costs, or holds what does.
    pub fn made(&self) -> Vec<String> {
        let files = super::files(&self.folder.join("made"));
        let names = files.keys().map(|path| path.display().to_string());
        names.filter(|name| name != "mark").collect()
    }

    /// The rules of the network, one on a line.
    pub fn rules(&self) -> (PathBuf, String) {
        let made = self.folder.join("made");
        let what = if self.cloud == "aws" { "group" } else { "nsg" };
        let files = super::files(&made);
        let ends = |path: &&PathBuf| path.extension().is_some_and(|end| end == what);
        let path = made.join(files.keys().find(ends).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        (path, text)
    }

    /// Who the network lets in to SSH.
    pub fn lets_in(&self) -> String {
        let (_, text) = self.rules();
        let from = |line: &str| line.split(' ').next().unwrap().to_owned();
        text.lines().map(from).collect::<Vec<_>>().join(" ")
    }

    /// The calls until now, which are then forgotten.
    pub fn calls(&self) -> Vec<String> {
        let path = self.folder.join("calls");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(path);
        text.lines().map(str::to_owned).collect()
    }

    fn env(&self) -> [(&str, &str); 3] {
        // The person's own settings change nothing.
        [
            ("MESA_TEST_BASE_URL", &self.base),
            ("AWS_PROFILE", "reef"),
            ("AZURE_CONFIG_DIR", "/x"),
        ]
    }

    pub fn said(&self, args: &[&str]) -> Value {
        self.door
            .mac
            .said(&[args, &["--json"]].concat(), "", &self.env())
    }

    pub fn data(&self, args: &[&str]) -> Value {
        let said = self.said(args);
        assert_eq!(said["ok"], true, "{said}");
        said["data"].clone()
    }

    pub fn create(&self, more: &[&str]) -> Value {
        self.data(&[&["machines", "create", self.cloud], more].concat())
    }

    /// The same for `harbor-box`, with the yes.
    pub fn go(&self, more: &[&str]) -> Value {
        self.create(&[&["--name", "harbor-box", "--yes"], more].concat())
    }

    /// Goes on until it stops, asks or is done.
    pub fn all(&self, more: &[&str]) -> Value {
        until_stopped(|| self.go(more))
    }

    pub fn delete(&self) -> Value {
        self.data(&["machines", "delete", "harbor-box", "--yes"])
    }

    /// Runs `args` until `call` ends it; whether it did.
    pub fn cut(&self, call: &str, args: &[&str]) -> bool {
        let args = [args, &["--json"]].concat();
        cut_at(&self.folder, call, || {
            self.door.mac.run(&args, "", &self.env()).0
        })
    }

    pub fn machines(&self) -> Value {
        self.data(&["machines"])["machines"].clone()
    }
}
