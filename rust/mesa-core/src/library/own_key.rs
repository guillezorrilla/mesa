//! This person's own key for a Company library, on this Mac: made in the Secure Enclave, where it cannot
//! be copied out and signs only after a touch, and used through what macOS ships for SSH. It is not
//! in `library/`, which leaving a library removes.

use std::path::PathBuf;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::signature::{self, Key};

const KEYGEN: &str = "/usr/bin/ssh-keygen";
const ENCLAVE: &str = "/usr/sbin/sc_auth";
const PROVIDER: &str = "/usr/lib/ssh-keychain.dylib";
/// How long a person has to touch.
const TOUCH_SECONDS: u64 = 120;

pub struct OwnKey {
    dir: PathBuf,
    profile: String,
}

impl OwnKey {
    pub fn here(call: &Call) -> OwnKey {
        let root = crate::profile::context::path_of(call, "root");
        OwnKey {
            dir: PathBuf::from(root).join("library-key"),
            profile: crate::profile::context::current(call),
        }
    }

    pub fn public(&self) -> Option<Key> {
        public(&std::fs::read_to_string(self.dir.join("key.pub")).ok()?)
    }

    /// The key, made when there is none. Making one asks for no touch.
    pub fn made(&self) -> Result<Key, Failure> {
        if let Some(key) = self.public() {
            return Ok(key);
        }
        let label = format!("mesa-library-{}", self.profile);
        let before = identities().ok_or_else(no_enclave)?;
        let args = [
            "create-ctk-identity",
            "-l",
            &label,
            "-k",
            "p-256-ne",
            "-t",
            "bio",
        ];
        let made = crate::shared::process::run(ENCLAVE, &args, 60);
        let after = identities().unwrap_or_default();
        let new = after.into_iter().find(|id| !before.contains(id));
        let Some(id) = new.filter(|_| made.is_some_and(|ran| ran.ok)) else {
            return Err(no_enclave());
        };
        self.fetched(&id).inspect_err(|_| {
            // Of no use to anyone without its handle.
            let _ = crate::shared::process::run(ENCLAVE, &["delete-ctk-identity", "-h", &id], 60);
        })
    }

    /// SSH's handle of the key `id`, which is no secret without this Mac, put in `dir`.
    fn fetched(&self, id: &str) -> Result<Key, Failure> {
        let failed = |why: String| Failure::internal(format!("the key could not be made: {why}"));
        let new = self.dir.with_extension("new");
        let _ = std::fs::remove_dir_all(&new);
        let io = |e: std::io::Error| failed(e.to_string());
        std::fs::create_dir_all(&new).map_err(io)?;
        let own = std::os::unix::fs::PermissionsExt::from_mode(0o700);
        std::fs::set_permissions(&new, own).map_err(io)?;
        // It writes into the folder it runs in, and asks for a PIN that such a key has not.
        let line = "cd \"$MESA_KEY_DIR\" && exec \"$MESA_KEYGEN\" -w \"$SSH_SK_PROVIDER\" -K -N ''";
        let env = [
            ("MESA_KEY_DIR", &*new.to_string_lossy()),
            ("MESA_KEYGEN", &crate::shared::process::program(KEYGEN)),
            ("SSH_SK_PROVIDER", PROVIDER),
            ("SSH_ASKPASS_REQUIRE", "never"),
            ("KEYCHAIN_CERTIFICATES", id),
        ];
        let ran = crate::shared::process::shell(line, 60, &env, b"\n\n");
        let files = std::fs::read_dir(&new).map_err(io)?.flatten();
        let pubs = files
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pub"));
        let [file] = &pubs.collect::<Vec<_>>()[..] else {
            let said = ran.map(|ran| ran.stderr).unwrap_or_default();
            return Err(failed(crate::shared::untrusted::clean(&said)));
        };
        let text = std::fs::read_to_string(file).map_err(io)?;
        let key = public(&text).ok_or_else(|| failed("it needs no touch".into()))?;
        std::fs::rename(file.with_extension(""), new.join("key")).map_err(io)?;
        std::fs::rename(file, new.join("key.pub")).map_err(io)?;
        std::fs::write(new.join("id"), id).map_err(io)?;
        std::fs::rename(&new, &self.dir).map_err(io)?;
        Ok(key)
    }

    /// `text` signed for `namespace`, after a touch.
    pub fn sign(&self, text: &str, namespace: &str) -> Result<String, Failure> {
        let none = || {
            Failure::new(
                "not_found",
                "this Mac has no key for the library; make one with mesa library key --new",
            )
        };
        let key = self.public().ok_or_else(none)?;
        let id = std::fs::read_to_string(self.dir.join("id")).map_err(|_| none())?;
        let file = self.dir.join("key");
        let args = [
            "-Y",
            "sign",
            "-n",
            namespace,
            "-f",
            &*file.to_string_lossy(),
        ];
        let env = [
            ("SSH_SK_PROVIDER", PROVIDER),
            ("KEYCHAIN_CERTIFICATES", id.trim()),
        ];
        let ran = crate::shared::process::run_input_env(
            KEYGEN,
            &args,
            TOUCH_SECONDS,
            text.as_bytes(),
            &env,
        );
        let signed = ran.filter(|ran| ran.ok).map(|ran| ran.stdout);
        // Read as every other Mac will.
        let good = |s: &String| signature::signer(s, text.as_bytes(), namespace, &[key]).is_some();
        signed.filter(good).ok_or_else(|| {
            Failure::new(
                "not_signed",
                "nothing was signed or sent: this Mac's key needs your touch",
            )
        })
    }
}

/// The key of a line as SSH writes it, `<type> <base64> <comment>`.
pub fn public(line: &str) -> Option<Key> {
    let mut words = line.split_whitespace();
    signature::key(words.next()?, words.next()?)
}

fn no_enclave() -> Failure {
    let message = "this Mac could not make a key behind Touch ID; it needs Touch ID, and a macOS that keeps SSH keys in the Secure Enclave";
    Failure::new("no_touch_id", message)
}

/// The ids of the keys in this Mac's Secure Enclave.
fn identities() -> Option<Vec<String>> {
    let ran = crate::shared::process::run(ENCLAVE, &["list-ctk-identities"], 30)?;
    let id = |word: &&str| word.len() == 40 && word.bytes().all(|b| b.is_ascii_hexdigit());
    let ids = ran.stdout.split_whitespace().filter(id).map(str::to_owned);
    ran.ok.then(|| ids.collect())
}
