//! JS bindings for `src/profile/paths.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `profilesDir`.
#[napi(js_name = "profilesDir")]
pub fn profiles_dir(home: String) -> napi::Result<String> {
    run(move || {
        let out = port::profiles_dir(home)?;
        Ok(out)
    })
}

/// `resolveProfileName`.
#[napi(js_name = "resolveProfileName")]
pub fn resolve_profile_name(flag: Option<String>, env: String) -> napi::Result<String> {
    run(move || {
        let env = crate::js::from_json(&env)?;
        let out = port::resolve_profile_name(flag, env)?;
        Ok(out)
    })
}

/// `fitsUnixSocket`.
#[napi(js_name = "fitsUnixSocket")]
pub fn fits_unix_socket(path: String) -> napi::Result<bool> {
    run(move || {
        let out = port::fits_unix_socket(path)?;
        Ok(out)
    })
}

/// `appProfileFile`.
#[napi(js_name = "appProfileFile")]
pub fn app_profile_file(home: String) -> napi::Result<String> {
    run(move || {
        let out = port::app_profile_file(home)?;
        Ok(out)
    })
}

/// `tmuxSocketOf`.
#[napi(js_name = "tmuxSocketOf")]
pub fn tmux_socket_of(profile: String) -> napi::Result<String> {
    run(move || {
        let out = port::tmux_socket_of(profile)?;
        Ok(out)
    })
}

/// `profileOfTmuxSocket`.
#[napi(js_name = "profileOfTmuxSocket")]
pub fn profile_of_tmux_socket(socket: String) -> napi::Result<String> {
    run(move || {
        let out = port::profile_of_tmux_socket(socket)?;
        crate::js::to_json(&out)
    })
}

/// `profilePaths`.
#[napi(js_name = "profilePaths")]
pub fn profile_paths(home: String, profile: String) -> napi::Result<String> {
    run(move || {
        let out = port::profile_paths(home, profile)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

/// `profilesDir` over the binary wire.
#[napi(js_name = "profilesDirWire")]
pub fn profiles_dir_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let home: String = r.string16()?;
        let out = &port::profiles_dir(home)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_RESOLVE_PROFILE_NAME_1: wire::Schema = wire::Schema::Dyn;

/// `resolveProfileName` over the binary wire.
#[napi(js_name = "resolveProfileNameWire")]
pub fn resolve_profile_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let flag: Option<String> = r.opt_js(|r| r.string16())?;
        let env: serde_json::Value = wire::read_value(r, &S_RESOLVE_PROFILE_NAME_1)?;
        let out = &port::resolve_profile_name(flag, env)?;
        w.string16(out);
        Ok(())
    })
}

/// `fitsUnixSocket` over the binary wire.
#[napi(js_name = "fitsUnixSocketWire")]
pub fn fits_unix_socket_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: String = r.string16()?;
        let out = &port::fits_unix_socket(path)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `appProfileFile` over the binary wire.
#[napi(js_name = "appProfileFileWire")]
pub fn app_profile_file_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let home: String = r.string16()?;
        let out = &port::app_profile_file(home)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `tmuxSocketOf` over the binary wire.
#[napi(js_name = "tmuxSocketOfWire")]
pub fn tmux_socket_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let profile: String = r.string16()?;
        let out = &port::tmux_socket_of(profile)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_PROFILE_OF_TMUX_SOCKET_OUT: wire::Schema = wire::Schema::Dyn;

/// `profileOfTmuxSocket` over the binary wire.
#[napi(js_name = "profileOfTmuxSocketWire")]
pub fn profile_of_tmux_socket_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let socket: String = r.string16()?;
        let out = &port::profile_of_tmux_socket(socket)?;
        wire::write_value(w, out, &S_PROFILE_OF_TMUX_SOCKET_OUT)?;
        Ok(())
    })
}

static S_PROFILE_PATHS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("root", wire::Schema::Str16),
    ("config", wire::Schema::Str16),
    ("registry", wire::Schema::Str16),
    ("sessions", wire::Schema::Str16),
    ("events", wire::Schema::Str16),
    ("listing", wire::Schema::Str16),
    ("lineCounts", wire::Schema::Str16),
    ("fetches", wire::Schema::Str16),
    ("logs", wire::Schema::Str16),
    ("serverLogs", wire::Schema::Str16),
    ("journals", wire::Schema::Str16),
    ("hosts", wire::Schema::Str16),
    ("commandSocket", wire::Schema::Str16),
    ("runs", wire::Schema::Str16),
    ("generalRuns", wire::Schema::Str16),
    ("cloudAsks", wire::Schema::Str16),
    ("cloudDeploys", wire::Schema::Str16),
    ("checks", wire::Schema::Str16),
    ("costs", wire::Schema::Str16),
    ("decisions", wire::Schema::Str16),
    ("decisionLog", wire::Schema::Str16),
    ("attachScripts", wire::Schema::Str16),
    ("bin", wire::Schema::Str16),
    ("worktrees", wire::Schema::Str16),
    ("worktreeSizes", wire::Schema::Str16),
    ("checkouts", wire::Schema::Str16),
    ("handoffs", wire::Schema::Str16),
    ("usage", wire::Schema::Str16),
    ("notifications", wire::Schema::Str16),
    ("prs", wire::Schema::Str16),
    ("prVoice", wire::Schema::Str16),
    ("prEvents", wire::Schema::Str16),
    ("prBranches", wire::Schema::Str16),
    ("reviewNotes", wire::Schema::Str16),
    ("reports", wire::Schema::Str16),
    ("tasks", wire::Schema::Str16),
    ("placements", wire::Schema::Str16),
    ("prompts", wire::Schema::Str16),
    ("automations", wire::Schema::Str16),
    ("automationState", wire::Schema::Str16),
    ("tickets", wire::Schema::Str16),
    ("pendingImportNotes", wire::Schema::Str16),
    ("importProgress", wire::Schema::Str16),
    ("backups", wire::Schema::Str16),
    ("tmuxSocket", wire::Schema::Str16),
]);

/// `profilePaths` over the binary wire.
#[napi(js_name = "profilePathsWire")]
pub fn profile_paths_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let home: String = r.string16()?;
        let profile: String = r.string16()?;
        let out = &port::profile_paths(home, profile)?;
        wire::write_value(w, out, &S_PROFILE_PATHS_OUT)?;
        Ok(())
    })
}
