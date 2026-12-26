//! A host's own program put in the person's own folder, with no administrator: its maker's file, checked
//! against the sum its maker published for it.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::github::typed;
use super::hosts::Host;
use crate::agents::sign_in::talk::Why;
use crate::shared::net::http::download;

/// Several times what either has.
const MOST: usize = 400 << 20;
const SECONDS: u64 = 600;

struct Release {
    /// The file and the list of sums it is in.
    file: String,
    sums: String,
    /// Where the program is in it, when it is packed.
    inside: Option<String>,
}

/// A version as it goes in an address.
fn version(text: &str) -> Option<&str> {
    let plain = |b: u8| b.is_ascii_digit() || b == b'.';
    (!text.is_empty() && text.len() < 20 && text.bytes().all(plain)).then_some(text)
}

fn github() -> Option<Release> {
    let latest = "https://github.com/cli/cli/releases/latest";
    let answer = crate::shared::net::http::get_no_redirect(latest, &[], 30)?.ok()?;
    let at = answer.header("location")?;
    let v = version(at.rsplit_once("/v")?.1)?;
    let arch = arch("amd64")?;
    let from = format!("https://github.com/cli/cli/releases/download/v{v}");
    Some(Release {
        file: format!("{from}/gh_{v}_linux_{arch}.tar.gz"),
        sums: format!("{from}/gh_{v}_checksums.txt"),
        inside: Some(format!("gh_{v}_linux_{arch}/bin/gh")),
    })
}

fn atlassian() -> Option<Release> {
    let from = "https://teamwork-graph.atlassian.com/cli";
    // Its installer is read for the version and never run: it writes in the person's shell files.
    let installer = download(&format!("{from}/install"), 1 << 20, 30)?;
    let installer = String::from_utf8_lossy(&installer);
    let v = installer.split_once("DEFAULT_VERSION=\"")?.1;
    let v = version(v.split_once('"')?.0)?;
    let arch = arch("x64")?;
    Some(Release {
        file: format!("{from}/twg-linux-{arch}-v{v}"),
        sums: format!("{from}/SHA256SUMS-v{v}"),
        inside: None,
    })
}

/// This computer's kind of processor, `intel` being the maker's word for the other one.
fn arch(intel: &'static str) -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some(intel),
        "aarch64" => Some("arm64"),
        _ => None,
    }
}

/// The sum `list` has for the file `name`.
fn sum<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    list.lines().find_map(|line| {
        let (sum, of) = line.split_once(char::is_whitespace)?;
        (of.trim().trim_start_matches('*') == name).then_some(sum)
    })
}

/// Installs it; a program that is there is never replaced.
pub fn install(host: &Host) -> Result<(), Why> {
    let release = match host.token {
        None => github(),
        Some(_) => atlassian(),
    };
    let release = release.ok_or(Why::Install)?;
    let file = download(&release.file, MOST, SECONDS).ok_or(Why::Install)?;
    let sums = download(&release.sums, 1 << 20, 60).ok_or(Why::Install)?;
    let name = release.file.rsplit('/').next().unwrap_or_default();
    let list = String::from_utf8_lossy(&sums);
    let published = sum(&list, name).ok_or(Why::Checksum)?;
    if !published.eq_ignore_ascii_case(&crate::shared::hash::sha256(&file)) {
        return Err(Why::Checksum);
    }
    put(host.tool, &file, release.inside.as_deref()).ok_or(Why::Install)
}

/// A folder of this install, gone when it ends.
struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The program of `file` in ~/.local/bin, whole or not at all. gh is there by a link, which Mesa's own can take the
/// place of (github/typed.rs).
fn put(name: &str, file: &[u8], inside: Option<&str>) -> Option<()> {
    let own = typed::program();
    let folder = match name {
        "gh" => own.parent()?.to_owned(),
        _ => Path::new(&crate::profile::context::home()).join(".local/bin"),
    };
    std::fs::create_dir_all(&folder).ok()?;
    let work = Work(folder.join(format!(".mesa-{name}-{}", std::process::id())));
    std::fs::create_dir(&work.0).ok()?;
    let got = work.0.join("file");
    let mut out = std::fs::File::create(&got).ok()?;
    out.write_all(file).and_then(|()| out.sync_all()).ok()?;
    // A file open for writing does not run.
    drop(out);
    let program = match inside {
        None => got,
        Some(inside) => {
            let (from, to) = (got.to_str()?, work.0.to_str()?);
            let args = ["-xzf", from, "-C", to, inside];
            crate::shared::process::run("tar", &args, 60).filter(|ran| ran.ok)?;
            work.0.join(inside)
        }
    };
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).ok()?;
    // Fails where one is, which a person put there meanwhile.
    match (std::fs::hard_link(&program, folder.join(name)), name) {
        // One of Mesa's whose link is gone.
        (Err(e), "gh") if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        (done, _) => done.ok()?,
    }
    if name == "gh" {
        typed::place(false)?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_and_a_sum_are_read_strictly() {
        assert_eq!(version("2.108.0"), Some("2.108.0"));
        for other in ["", "2.1/../x", "latest"] {
            assert_eq!(version(other), None);
        }
        let list = "aa  gh_1_linux_arm64.tar.gz\nbb *gh_1_linux_amd64.tar.gz\n";
        assert_eq!(sum(list, "gh_1_linux_amd64.tar.gz"), Some("bb"));
        assert_eq!(sum(list, "linux_amd64.tar.gz"), None);
    }
}
