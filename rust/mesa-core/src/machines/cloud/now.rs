//! What a cloud is doing for a machine while it is made or deleted, in a sentence for the page that waits: one
//! process does it, and `mesa machines list` reads it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Said until it is dropped.
pub struct Now(PathBuf);

fn file(name: &str) -> PathBuf {
    Path::new(&crate::profile::context::home())
        .join(".mesa/.machine-now")
        .join(name)
}

impl Now {
    pub fn of(name: &str) -> Now {
        Now(file(name))
    }
}

impl Drop for Now {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// One that cannot be said is no reason to stop.
pub fn says(name: &str, what: &str) {
    let file = file(name);
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let text = format!("{} {what}", std::process::id());
    let _ = crate::shared::state::write_atomic(&file, text.as_bytes(), 0o600);
}

/// Waits until no other process works on `name`: a window that was closed goes on making it, and what comes next
/// is read only after that.
pub fn over(name: &str) {
    // Longer than any part takes: another process may have the number of one that is gone.
    let until = Instant::now() + Duration::from_secs(20 * 60);
    while read(name).is_some() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// None when the process that said it is gone.
pub fn read(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file(name)).ok()?;
    let (pid, what) = text.split_once(' ')?;
    let pid: f64 = pid.parse().ok().filter(|pid| *pid > 0.0)?;
    crate::shared::process::alive(pid).then(|| what.to_owned())
}
