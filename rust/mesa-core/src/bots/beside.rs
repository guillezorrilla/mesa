//! A `mesa` command that runs beside this process: an agent takes seconds to start or to wake, and
//! neither a hook nor the app waits for that.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use crate::cli::dispatch::Call;

/// Starts `mesa <args>` and waits for nothing. One that does not start is made up for by the next look
/// at what it was for.
pub(crate) fn begin(call: &Call, args: &[&str]) {
    let Some(me) = crate::shared::self_path::me() else {
        return;
    };
    let _ = Command::new(&me[0])
        .args(&me[1..])
        .args([
            "--profile",
            &crate::profile::context::current(call),
            "--json",
        ])
        .args(args)
        // What it does is Mesa's, not work of the bot whose session this may be.
        .env_remove("MESA_SESSION_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}
