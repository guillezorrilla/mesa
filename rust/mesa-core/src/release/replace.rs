//! `mesa update install` on Linux: this binary replaced by a newer release's, whole or not at all
//! (ADR-0049). What runs goes on with the binary it started with.

use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cli::output::Failure;

/// Several times what a release's file has.
const MOST: usize = 200 << 20;
const SECONDS: u64 = 600;

/// The new binary beside the one it replaces, gone unless it took its place.
struct Beside(PathBuf);

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Puts `version`'s build, one of a feed's `platforms`, in this binary's place, and gives its path.
pub fn with(version: &str, platforms: &Value) -> Result<String, Failure> {
    let arch = std::env::consts::ARCH;
    let build = &platforms[format!("linux-{arch}")];
    let (Some(url), Some(signature)) = (build["url"].as_str(), build["signature"].as_str()) else {
        let message = format!("Mesa {version} has no build for Linux on {arch}");
        return Err(Failure::new("not_found", message));
    };
    let me = crate::shared::self_path::me().and_then(|words| words.into_iter().next());
    let me = me.ok_or_else(|| Failure::internal("cannot tell where this mesa is"))?;
    let kept = |why: String| {
        Failure::internal(format!(
            "Mesa {version} was not installed, and {me} is as it was: {why}"
        ))
    };
    let io = |e: std::io::Error| kept(e.to_string());
    let folder = Path::new(&me).parent().unwrap_or(Path::new("/"));
    let new = Beside(folder.join(format!(".mesa-{}.new", std::process::id())));
    // Made first, so that a folder that takes no file says so before the download.
    let mut options = std::fs::OpenOptions::new();
    let opened = options
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(&new.0);
    let mut file = opened.map_err(io)?;
    let packed = crate::shared::net::http::download(url, MOST, SECONDS)
        .ok_or_else(|| kept(format!("{url} could not be downloaded")))?;
    super::signed::check(&packed, signature, version)
        .map_err(|why| kept(format!("the file at {url} is refused, as {why}")))?;
    let mut binary = Vec::new();
    let mut unpacked = flate2::read::GzDecoder::new(&packed[..]);
    unpacked.read_to_end(&mut binary).map_err(io)?;
    file.write_all(&binary).map_err(io)?;
    file.sync_all().map_err(io)?;
    // A file open for writing does not run.
    drop(file);
    // That it runs here: another architecture's or a newer system's does not.
    let path = new.0.display().to_string();
    let ran = crate::shared::process::run("env", &[&path, "--version"], 20);
    match ran {
        Some(ran) if ran.ok && ran.stdout.trim() == version => {}
        Some(ran) => {
            let said = ran.detail().unwrap_or_default().to_owned();
            return Err(kept(format!("it does not run on this machine: {said}")));
        }
        None => return Err(kept("it does not run on this machine".into())),
    }
    std::fs::rename(&new.0, &me).map_err(io)?;
    let _ = std::fs::File::open(folder).and_then(|folder| folder.sync_all());
    Ok(me)
}
