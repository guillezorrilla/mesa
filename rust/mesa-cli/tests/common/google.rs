//! A Google account nobody pays for (ADR-0058): a fake `gcloud` that keeps projects, networks, disks and machines
//! as files in a folder, with every call in `calls`. A call it does not know fails, so one that changes shows
//! here. The machine is the door's, whose `ssh` goes through the gateway's command when it is given one.

use std::path::PathBuf;

use serde_json::Value;

use super::door::{Door, KEY};

const GCLOUD: &str = r#"G=@GOOGLE@
touch "$G/fails"
echo "$*" >>"$G/calls"
env | grep -E '^(CLOUDSDK_|GOOGLE_APP)' >"$G/env"
flag() { local f=$1 a; shift; for a in "$@"; do case $a in "$f="*) printf '%s' "${a#*=}"; return ;; esac; done; }
no() { echo "ERROR: (gcloud.$(echo "$1" | tr ' ' .)) $2" >&2; exit 1; }
what="$1 $2 $3 $4"
p=$G/projects/$(flag --project "$@")
one() { [ -f "$1" ] && cat "$1"; }
all() { local first=1 f; printf '['; for f in "$@"; do [ -f "$f" ] || continue; [ $first ] || printf ','; first=; cat "$f"; done; echo ']'; }
# A line of `fails`: the start of a call, then what Google says to it.
while IFS='|' read -r call said; do
  [ -n "$call" ] && case "$*" in "$call"*) no "$2" "$said" ;; esac
done <"$G/fails"
case "$1" in auth) ;; *) [ -f "$G/account" ] || no auth "Your current active account [x] does not have any valid credentials" ;; esac
# A cut: the call is done, or not even that, and Mesa's process ends with it.
cut() { [ -f "$G/cut" ] && case "$ARGS" in "$(cat "$G/cut")"*) rm "$G/cut"; kill -9 $PPID; exit 1 ;; esac; }
ARGS=$*
trap cut EXIT
case "$what" in
  "auth login "*) echo otter@tide.example >"$G/account" ;;
  "auth list "*) if [ -f "$G/account" ]; then echo "[{\"account\":\"$(cat "$G/account")\",\"status\":\"ACTIVE\"}]"; else echo '[]'; fi ;;
  "auth revoke "*) rm "$G/account" ;;
  "billing accounts list "*) cat "$G/billing" ;;
  "billing projects link "*) echo "$(flag --billing-account "$@")" >"$G/projects/$4/linked" ;;
  "billing projects describe "*) echo '{"billingEnabled": true}' ;;
  "projects list "*) all "$G"/projects/*/project ;;
  "projects create "*)
    [ -d "$G/projects/$3" ] && no "$2" "Project ID $3 is already in use: already exists"
    mkdir -p "$G/projects/$3"
    echo "{\"projectId\":\"$3\",\"name\":\"Mesa machine\",\"lifecycleState\":\"ACTIVE\"}" >"$G/projects/$3/project" ;;
  "services enable "*) [ -d "$p" ] || no services "PERMISSION_DENIED"; touch "$p/on" ;;
  "compute networks create "*) [ -f "$p/network.$4" ] && no "$2" "The resource '$4' already exists"; echo "{\"name\":\"$4\"}" >"$p/network.$4" ;;
  "compute networks subnets create") [ -f "$p/subnet.$5" ] && no "$2" "The resource '$5' already exists"; touch "$p/subnet.$5" ;;
  "compute firewall-rules create "*) [ -f "$p/rule.$4" ] && no "$2" "The resource '$4' already exists"; echo "$(flag --source-ranges "$@") $(flag --rules "$@")" >"$p/rule.$4" ;;
  "compute networks get-effective-firewalls "*)
    echo "{\"firewalls\":[{\"name\":\"$4\",\"direction\":\"INGRESS\",\"sourceRanges\":[\"35.235.240.0/20\"],\"allowed\":[{\"IPProtocol\":\"tcp\",\"ports\":[\"22\"]}]}],\"firewallPolicys\":[$(cat "$G/policy" 2>/dev/null)]}" ;;
  "compute firewall-rules delete "*) rm "$p/rule.$4" 2>/dev/null || no "$2" "The resource '$4' was not found" ;;
  "compute networks subnets delete") rm "$p/subnet.$5" 2>/dev/null || no "$2" "The resource '$5' was not found" ;;
  "compute networks delete "*) rm "$p/network.$4" 2>/dev/null || no "$2" "The resource '$4' was not found" ;;
  "compute instances list "*) [ -f "$p/on" ] || no compute "Compute Engine API has not been used in project x"; all "$p"/vm.* ;;
  "compute disks list "*) all "$p"/disk.* ;;
  "compute addresses list "*) [ -f "$G/kept" ] && echo '[{"name":"buoy","address":"203.0.113.9"}]' || echo '[]' ;;
  "compute instances create "*)
    [ -f "$p/vm.$4" ] && no "$2" "The resource '$4' already exists"
    d=$(flag --create-disk "$@"); d=${d#*name=}; d=${d%%,*}
    [ -f "$p/disk.$d" ] && no "$2" "The resource '$d' already exists"
    m=$(flag --labels "$@") n=$(($(cat "$G/ids" 2>/dev/null || echo 70) + 1)); echo $n >"$G/ids"
    echo "{\"name\":\"$d\",\"id\":\"9$n\"}" >"$p/disk.$d"
    keys=$(flag --metadata "$@"); keys=${keys#*ssh-keys=mesa:}
    mkdir -p "@THERE@/.ssh"; printf '# Added by Google\n%s\n' "$keys" >"@THERE@/.ssh/authorized_keys"
    echo "{\"name\":\"$4\",\"id\":\"$n\",\"zone\":\"https://x/zones/$(flag --zone "$@")\",\"labels\":{\"mesa\":\"${m#mesa=}\"},\"networkInterfaces\":[{\"accessConfigs\":[{\"natIP\":\"203.0.113.9\"}]}]}" >"$p/vm.$4" ;;
  "compute instances get-guest-attributes "*)
    [ -f "$G/quiet" ] && no "$2" "The resource 'hostkeys/' was not found"
    set -- @KEY@; echo "[{\"namespace\":\"hostkeys\",\"key\":\"$1\",\"value\":\"$2\"}]" ;;
  "compute instances delete "*)
    [ -f "$p/vm.$4" ] || no "$2" "The resource '$4' was not found"
    [ -f "$G/stays" ] || rm "$p/vm.$4" "$p"/disk.mesa-* ;;
  "compute disks delete "*) rm "$p/disk.$4" ;;
  "compute start-iap-tunnel "*) [ -f "$p/vm.$3" ] || no compute "Error while connecting [4003]" ;;
  *) echo "fake gcloud: $*" >&2; exit 99 ;;
esac
"#;

pub const ONE: &str =
    r#"[{"name":"billingAccounts/0A1B2C-3D4E5F-0A1B2C","displayName":"Reef","open":true}]"#;

pub struct Google {
    pub door: Door,
    pub folder: PathBuf,
}

impl Google {
    /// With a sign-in and one way to pay.
    pub fn new() -> Google {
        let door = Door::new();
        let folder = door.mac.root.join("google");
        std::fs::create_dir_all(folder.join("projects")).unwrap();
        let gcloud = GCLOUD
            .replace("@GOOGLE@", &folder.to_string_lossy())
            .replace("@THERE@", &door.there.home.to_string_lossy())
            .replace("@KEY@", KEY);
        door.mac.tool("gcloud", &gcloud);
        // Its user needs no password for it, and its first start is over.
        door.there.tool("cloud-init", "");
        let google = Google { door, folder };
        google.set("account", "otter@tide.example\n");
        google.set("billing", ONE);
        google
    }

    pub fn set(&self, what: &str, text: &str) {
        std::fs::write(self.folder.join(what), text).unwrap();
    }

    pub fn unset(&self, what: &str) {
        std::fs::remove_file(self.folder.join(what)).unwrap();
    }

    /// The calls until now, which are then forgotten.
    pub fn calls(&self) -> Vec<String> {
        let path = self.folder.join("calls");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(path);
        text.lines().map(str::to_owned).collect()
    }

    /// `mesa machines create google` with `more`: its data.
    pub fn create(&self, more: &[&str]) -> Value {
        let args = [&["machines", "create", "google", "--json"], more].concat();
        self.data(&args)
    }

    /// The same for `harbor-box`, with the yes.
    pub fn go(&self, more: &[&str]) -> Value {
        self.create(&[&["--name", "harbor-box", "--yes"], more].concat())
    }

    /// Goes on until it stops, asks or is done.
    pub fn all(&self, more: &[&str]) -> Value {
        loop {
            let said = self.go(more);
            assert!(said["at"] != "sign-in", "nobody is signed in: {said}");
            if said["at"] == "done" || said.get("why").is_some() || said.get("needs").is_some() {
                return said;
            }
        }
    }

    pub fn delete(&self) -> Value {
        self.data(&["machines", "delete", "harbor-box", "--yes", "--json"])
    }

    pub fn data(&self, args: &[&str]) -> Value {
        let said = self.door.mac.said(args, "", &[]);
        assert_eq!(said["ok"], true, "{said}");
        said["data"].clone()
    }

    /// What is there in all projects: machines, disks, networks and rules, by the start of their file.
    pub fn there(&self, what: &str) -> usize {
        let files = super::files(&self.folder.join("projects"));
        let name = |path: &PathBuf| path.file_name().unwrap().to_string_lossy().into_owned();
        files
            .keys()
            .filter(|path| name(path).starts_with(what))
            .count()
    }

    pub fn machines(&self) -> Value {
        self.data(&["machines", "--json"])["machines"].clone()
    }
}
