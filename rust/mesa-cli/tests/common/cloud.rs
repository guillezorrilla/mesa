//! A fake aws and gcloud for the commands `mesa share store guide` prints: an account in a folder, with
//! every call in `calls`. A call they do not know fails, so a command that changes shows here.

use std::path::PathBuf;
use std::process::Command;

use super::Live;

const AWS: &str = r#"#!/bin/bash
echo "aws $*" >>"$CLOUD/calls"
flag() { local f=$1; shift; while [ $# -gt 1 ]; do [ "$1" = "$f" ] && { printf '%s' "$2"; return; }; shift; done; }
no() { echo "An error occurred ($1) when calling the $2 operation: $1" >&2; exit 254; }
b=$CLOUD/buckets/$(flag --bucket "$@") u=$CLOUD/users/$(flag --user-name "$@")
[ "$CLOUD_FAILS" = "$2" ] && no Broken "$2"
case "$1 $2" in
  "sts get-caller-identity") echo 111122223333 ;;
  "s3api head-bucket")
    [ -e "$b.foreign" ] && no 403 HeadBucket
    [ -d "$b" ] || no 404 HeadBucket
    cat "$b/region" ;;
  "s3api get-bucket-tagging") cat "$b/tag" 2>/dev/null || no NoSuchTagSet GetBucketTagging ;;
  "s3api create-bucket") mkdir "$b" && flag --region "$@" >"$b/region" ;;
  "s3api put-bucket-tagging") echo mesa >"$b/tag" ;;
  "s3api put-public-access-block") touch "$b/closed" ;;
  "s3api get-bucket-lifecycle-configuration")
    [ -e "$b/lifecycle" ] || no NoSuchLifecycleConfiguration GetBucketLifecycleConfiguration
    echo "$(grep -o '"Status"' "$b/lifecycle" | wc -l | tr -d ' ') $(sed 's/.*"ID":"\([^"]*\)".*/\1/' "$b/lifecycle")" ;;
  "s3api put-bucket-lifecycle-configuration") flag --lifecycle-configuration "$@" >"$b/lifecycle" ;;
  "s3api get-bucket-cors") [ -e "$b/cors" ] && echo 1 || no NoSuchCORSConfiguration GetBucketCors ;;
  "s3api put-bucket-cors") flag --cors-configuration "$@" >"$b/cors" ;;
  "iam get-user") cat "$u" 2>/dev/null || no NoSuchEntity GetUser ;;
  "iam list-access-keys") cat "$u.keys" 2>/dev/null || echo 0 ;;
  "iam create-user") t=$(flag --tags "$@"); echo "${t#*Value=}" >"$u" ;;
  "iam put-user-policy") flag --policy-document "$@" >"$u.policy" ;;
  "iam create-access-key") echo $(($(cat "$u.keys" 2>/dev/null || echo 0) + 1)) >"$u.keys"; echo "AKCOVE1:tide/secret+lantern=" ;;
  *) echo "fake aws: $*" >&2; exit 99 ;;
esac
"#;

const GCLOUD: &str = r#"#!/bin/bash
echo "gcloud $*" >>"$CLOUD/calls"
flag() { local f=$1 a; shift; for a in "$@"; do case $a in "$f="*) printf '%s' "${a#*=}"; return ;; esac; done; }
no() { echo "ERROR: (gcloud) $1" >&2; exit 1; }
b=$CLOUD/buckets/${4#gs://} f=$(flag --format "$@")
[ -n "$CLOUD_FAILS" ] && case "$*" in *"$CLOUD_FAILS"*) no "HTTPError 412: orgpolicy" ;; esac
case "$1 $2 $3" in
  "config get-value project") echo "$CLOUD_PROJECT" ;;
  "services list --enabled") cat "$CLOUD/iam" 2>/dev/null || true ;;
  "services enable iam.googleapis.com") echo iam >"$CLOUD/iam" ;;
  "storage buckets describe")
    [ -e "$b.foreign" ] && no "HTTPError 403: no access to gs://x"
    [ -d "$b" ] || no "gs://x not found: 404."
    case $f in
      *location*) cat "$b/region" ;;
      *made_by*) cat "$b/tag" 2>/dev/null || true ;;
      *uniform*) [ -e "$b/fine" ] && echo False || echo True ;;
      *lifecycle*) [ -e "$b/lifecycle" ] && echo "{ \"lifecycle_config\": $(cat "$b/lifecycle") }" || echo null ;;
      *cors*) [ -e "$b/cors" ] && echo "{ \"cors_config\": $(cat "$b/cors") }" || echo null ;;
    esac ;;
  "storage buckets create")
    for a in "${@:5}"; do case $a in
      --project=*|--location=*|--uniform-bucket-level-access|--public-access-prevention|--soft-delete-duration=*) ;;
      *) no "unrecognized arguments: $a" ;;
    esac; done
    mkdir "$b" && flag --location "$@" | tr a-z A-Z >"$b/region" ;;
  "storage buckets list") n=$(flag --filter "$@"); n=${n#name=}; [ ! -d "$CLOUD/buckets/$n" ] || [ -e "$CLOUD/buckets/$n/elsewhere" ] || echo "$n" ;;
  "storage buckets update")
    l=$(flag --lifecycle-file "$@") c=$(flag --cors-file "$@")
    m=$(flag --update-labels "$@")
    [ -z "$m" ] || echo "${m#made_by=}" >"$b/tag"
    [ -z "$l" ] || cp "$l" "$b/lifecycle"
    [ -z "$c" ] || cp "$c" "$b/cors" ;;
  "storage buckets add-iam-policy-binding") flag --condition "$@" >"$b/binding" ;;
  "iam service-accounts describe") cat "$CLOUD/users/$4" 2>/dev/null || no "NOT_FOUND: Unknown service account" ;;
  "iam service-accounts create") flag --description "$@" >"$CLOUD/users/$4@$CLOUD_PROJECT.iam.gserviceaccount.com" ;;
  "storage hmac create") echo "GOOGCOVE1:tide/secret+lantern=" ;;
  *) echo "fake gcloud: $*" >&2; exit 99 ;;
esac
"#;

pub struct Cloud {
    dir: PathBuf,
    /// A call that fails.
    pub fails: &'static str,
}

/// How a pasted command ended.
pub struct Ran {
    pub ok: bool,
    pub said: String,
    /// The last line it printed.
    pub line: String,
}

impl Cloud {
    pub fn new(live: &Live) -> Cloud {
        // Beside the home: the fakes hold the secret they hand out.
        let dir = live.home.parent().unwrap().join("cloud");
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        for (name, text) in [("aws", AWS), ("gcloud", GCLOUD), ("sleep", "#!/bin/sh\n")] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(dir.join("bin").join(name), text).unwrap();
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(dir.join("bin").join(name), mode).unwrap();
        }
        for folder in ["buckets", "users"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        Cloud { dir, fails: "" }
    }

    /// `command` pasted into a shell, as the provider's terminal runs it.
    pub fn paste(&self, command: &str) -> Ran {
        let out = Command::new("/bin/bash")
            .args(["-c", command])
            .env_clear()
            .env("PATH", format!("{}/bin:/usr/bin:/bin", self.dir.display()))
            .env("CLOUD", &self.dir)
            .env("CLOUD_FAILS", self.fails)
            .env("CLOUD_PROJECT", "lantern-cove")
            .current_dir(&self.dir)
            .output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let stdout = text(&out.stdout);
        Ran {
            ok: out.status.success(),
            line: stdout
                .trim_end()
                .lines()
                .last()
                .unwrap_or_default()
                .to_owned(),
            said: stdout + &text(&out.stderr),
        }
    }

    /// The account's file `path`, none when there is none.
    pub fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(path)).ok()
    }

    pub fn put(&self, path: &str, text: &str) {
        let path = self.dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The calls made since the last look.
    pub fn calls(&self) -> String {
        let calls = self.read("calls").unwrap_or_default();
        self.put("calls", "");
        calls
    }
}
