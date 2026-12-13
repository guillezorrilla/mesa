//! `mesa hook antigravity`: its PreInvocation hook's transient instruction (end-signals.ts
//! `antigravityInstruction`), printed as hook JSON.

use std::process::ExitCode;

use crate::dispatch::Call;

pub fn answer(_call: &Call, _payload: &str) -> Option<ExitCode> {
    None
}
